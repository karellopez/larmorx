// SPDX-License-Identifier: Apache-2.0
//! The table's own rules, and the service against a server of the test's own (nothing leaves this
//! computer).

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::table::{Installed, file};
use super::*;

// ---------------------------------------------------------------- the table

#[test]
fn the_table_is_whole() {
    let mut names = HashSet::new();
    let mut paths = HashSet::new();
    for s in TABLE {
        for word in [s.name, s.family] {
            assert_ne!(word, "all");
            assert!(
                !word.is_empty() && !word.contains(char::is_whitespace),
                "{word}"
            );
        }
        assert!(names.insert(s.name), "{} twice", s.name);
        assert!(!s.files.is_empty() && !s.owner.is_empty() && !s.licence.is_empty());
        for f in s.files {
            // (a program asks by the family and the path)
            assert!(paths.insert((s.family, f.path)), "{} twice", f.path);
            assert!(f.bytes > 0);
            digits(f.sha256);
            assert!(!f.path.starts_with('/') && !f.path.contains("..") && !f.path.contains('\\'));
            match f.source {
                Source::Text(t) => {
                    assert_eq!(
                        (t.len() as u64, sha256(t.as_bytes())),
                        (f.bytes, f.sha256.into())
                    );
                }
                Source::Archive(a, member) => {
                    digits(a.sha256);
                    assert!(member.ends_with(f.path.rsplit('/').next().unwrap()));
                }
                _ => {}
            }
            if let Some(url) = f.url() {
                assert!(url.starts_with("https://"), "{url}");
            }
        }
    }
    // a family's name is no set's of another one
    for s in TABLE {
        assert!(!names.contains(s.family), "{}", s.family);
    }
    let files = |family: &str| -> usize {
        let sets = TABLE.iter().filter(|s| s.family == family);
        sets.map(|s| s.files.len()).sum()
    };
    assert_eq!(files("freesurfer"), 113);
    // TemplateFlow's: each address names one version, which stays when a newer file comes
    let sets: Vec<&Set> = TABLE
        .iter()
        .filter(|s| s.family == "templateflow")
        .collect();
    assert!(sets.iter().all(|s| s.installed.unwrap().exact));
    for f in sets.iter().flat_map(|s| s.files) {
        let url = f.url().unwrap();
        let (path, version) = url.split_once("?versionId=").unwrap();
        assert_eq!(
            path,
            format!("https://templateflow.s3.amazonaws.com/{}", f.path)
        );
        assert_eq!(version.len(), 32, "{version}");
        let template = f
            .path
            .split('/')
            .next()
            .unwrap()
            .strip_prefix("tpl-")
            .unwrap();
        assert!(f.licence.unwrap().starts_with(&format!("{template}: ")));
    }
}

fn digits(sum: &str) {
    assert!(
        sum.len() == 64 && sum.bytes().all(|b| b"0123456789abcdef".contains(&b)),
        "{sum}"
    );
}

#[test]
fn freesurfer_s_addresses() {
    let url = |path: &str| {
        let sets = TABLE.iter().filter(|s| s.family == "freesurfer");
        sets.filter_map(|s| s.file(path)).next().unwrap().url()
    };
    let mask = "07fd8fd7f95492b2aed699864b0524241ca661bbe92cb302f365a1a0700f4fe7";
    let key = format!("SHA256E-s67108864--{mask}.4dfp.img");
    assert_eq!(
        url("average/711-2B_as_mni_average_305_mask.4dfp.img").unwrap(),
        format!(
            "https://surfer.nmr.mgh.harvard.edu/pub/dist/freesurfer/repo/annex.git/annex/objects/\
             10c/52c/{key}/{key}"
        )
    );
    assert_eq!(
        url("FreeSurferColorLUT.txt").unwrap(),
        "https://raw.githubusercontent.com/freesurfer/freesurfer/v8.2.0/distribution/\
         FreeSurferColorLUT.txt"
    );
    assert_eq!(url("build-stamp.txt"), None);
}

#[test]
fn what_a_set_takes_and_what_travels_for_it() {
    let set = |name: &str| TABLE.iter().find(|s| s.name == name).unwrap();
    // (the archive once, not once for each of its members)
    assert_eq!(set("fsl-standard").download_bytes(), 196_312_969);
    assert_eq!(set("fsl-standard").bytes(), 1_420_897);
    assert_eq!(
        set("sdcflows-syn").download_bytes(),
        set("sdcflows-syn").bytes()
    );
    assert_eq!(
        set("freesurfer-atlases").licences(),
        ["FreeSurfer Software License", "the MNI's notice"]
    );
    assert_eq!(
        [
            size(999),
            size(1000),
            size(999_999),
            size(1_406_977),
            size(71_651_552)
        ]
        .join(", "),
        "999 bytes, 1 kB, 999 kB, 1.4 MB, 72 MB"
    );
}

#[test]
fn the_cache_and_the_offline_setting() {
    let dir = |vars: &[(&str, &str)]| {
        let vars: HashMap<String, OsString> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), OsString::from(v)))
            .collect();
        cache_dir(&|n| vars.get(n).cloned())
    };
    assert_eq!(
        dir(&[(CACHE_ENV, "/data"), ("HOME", "/h")]),
        Some("/data".into())
    );
    assert_eq!(dir(&[]), None);
    if cfg!(windows) {
        let want = Path::new("L").join("larmorx").join("cache");
        assert_eq!(dir(&[("LOCALAPPDATA", "L")]), Some(want));
    } else if cfg!(target_os = "macos") {
        assert_eq!(
            dir(&[("HOME", "/h")]),
            Some("/h/Library/Caches/larmorx".into())
        );
    } else {
        assert_eq!(
            dir(&[("HOME", "/h"), (CACHE_ENV, "")]),
            Some("/h/.cache/larmorx".into())
        );
        assert_eq!(
            dir(&[("HOME", "/h"), ("XDG_CACHE_HOME", "/x")]),
            Some("/x/larmorx".into())
        );
    }
    for (value, off) in [("1", true), ("yes", true), ("0", false), ("", false)] {
        assert_eq!(
            offline(&|n| (n == OFFLINE_ENV).then(|| value.into())),
            off,
            "{value}"
        );
    }
    assert!(!offline(&|_| None));
}

// ---------------------------------------------------------------- a server

/// What the server does with a path.
#[derive(Clone, Copy)]
enum Does {
    /// The bytes, from where they are asked.
    Gives,
    /// The first bytes only, whatever it promised; a part from where it is asked.
    Breaks(usize),
    /// The same, and always from the start.
    BreaksWithoutParts(usize),
    /// A status.
    Refuses(u16),
}

type Requests = Arc<Mutex<Vec<String>>>;

struct Server {
    url: String,
    /// Path, the offset asked for, the user agent.
    requests: Requests,
}

/// `answers`: for each path the body and what is done at each request (the last one from then on).
fn server(answers: Vec<(&'static str, Vec<u8>, Vec<Does>)>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let requests = Requests::default();
    let seen = requests.clone();
    std::thread::spawn(move || {
        let mut count: HashMap<&str, usize> = HashMap::new();
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let _ = answer(stream, &answers, &mut count, &seen);
        }
    });
    Server { url, requests }
}

fn answer(
    mut stream: TcpStream,
    answers: &[(&'static str, Vec<u8>, Vec<Does>)],
    count: &mut HashMap<&'static str, usize>,
    seen: &Requests,
) -> io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let first = lines.next().unwrap_or(Ok(String::new()))?;
    let path = first.split(' ').nth(1).unwrap_or("").to_owned();
    let (mut from, mut agent) = (0, String::new());
    for line in lines {
        let line = line?;
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap_or((&line, ""));
        match name.to_ascii_lowercase().as_str() {
            "range" => {
                let digits = value
                    .trim()
                    .trim_start_matches("bytes=")
                    .trim_end_matches('-');
                from = digits.parse().unwrap();
            }
            "user-agent" => agent = value.trim().to_owned(),
            _ => {}
        }
    }
    seen.lock().unwrap().push(format!("{path} {from} {agent}"));
    let Some((name, body, does)) = answers.iter().find(|(p, _, _)| *p == path) else {
        return stream.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    };
    let k = count.entry(name).or_insert(0);
    let does = does[(*k).min(does.len() - 1)];
    *k += 1;
    let (from, until) = match does {
        Does::Refuses(status) => {
            let head =
                format!("HTTP/1.1 {status} No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return stream.write_all(head.as_bytes());
        }
        Does::Gives => (from, body.len()),
        Does::Breaks(n) => (from, body.len().min(from + n)),
        Does::BreaksWithoutParts(n) => (0, body.len().min(n)),
    };
    let (code, part) = match from {
        0 => ("200 OK", String::new()),
        n => (
            "206 Partial Content",
            format!(
                "Content-Range: bytes {n}-{}/{}\r\n",
                body.len() - 1,
                body.len()
            ),
        ),
    };
    let head = format!(
        "HTTP/1.1 {code}\r\nContent-Length: {}\r\n{part}Accept-Ranges: bytes\r\nConnection: close\r\n\r\n",
        body.len() - from
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&body[from..until])
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn body(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * i % 251) as u8).collect()
}

fn quick(_: &str) -> Manners {
    Manners {
        pause: Duration::ZERO,
        tries: 3,
        wait: Duration::from_millis(10),
        closed: Duration::ZERO,
    }
}

/// Each program that this computer has, alone.
fn each_tool() -> Vec<Tool> {
    let has = |t: &Tool| {
        let (Tool::Curl(p) | Tool::Wget(p) | Tool::Python(p)) = t;
        let shown = std::process::Command::new(p).arg("--version").output();
        shown.is_ok_and(|o| o.status.success())
    };
    let found: Vec<Tool> = tools().into_iter().filter(has).collect();
    // (every computer that tests larmorx has curl: Windows 10 and later, macOS, Linux)
    assert!(matches!(found.first(), Some(Tool::Curl(_))), "{found:?}");
    found
}

/// A call's result and the lines it said.
fn with<T>(
    vars: &[(&str, &Path)],
    table: &[Set],
    tools: Vec<Tool>,
    call: impl FnOnce(&mut Service<'_>) -> T,
) -> (T, Vec<String>) {
    let env = |n: &str| {
        let found = vars.iter().find(|(k, _)| *k == n);
        found.map(|(_, v)| v.as_os_str().to_owned())
    };
    let mut said = Vec::new();
    let mut talk = |line: &str| said.push(line.to_owned());
    let mut service = Service::new(&env, &mut talk)
        .with_table(table)
        .with_tools(tools);
    service.manners = quick;
    let out = call(&mut service);
    (out, said)
}

fn listing(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_file_is_kept_only_when_it_is_whole_and_right() {
    let whole = body(300_000);
    let sum = sha256(&whole);
    for tool in each_tool() {
        let s = server(vec![
            ("/good", whole.clone(), vec![Does::Gives]),
            ("/breaks", whole.clone(), vec![Does::Breaks(100_000)]),
            (
                "/short",
                whole.clone(),
                vec![Does::BreaksWithoutParts(1000)],
            ),
            (
                "/busy",
                whole.clone(),
                vec![Does::Refuses(503), Does::Refuses(429), Does::Gives],
            ),
            ("/never", whole.clone(), vec![Does::Refuses(503)]),
        ]);
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("a cache");
        let get = |path: &str, bytes: usize, sum: &str| {
            let to = cache.join("new").join(format!("{}.img", &path[1..]));
            let url = format!("{}{path}", s.url);
            let item = Item {
                url: &url,
                bytes: bytes as u64,
                sha256: sum,
                to: &to,
            };
            let (r, said) = with(&[(CACHE_ENV, &cache)], &[], vec![tool.clone()], |s| {
                s.download(&item)
            });
            if r.is_ok() {
                assert_eq!(std::fs::read(&to).unwrap(), whole);
            } else {
                assert!(!to.exists());
            }
            (r.map_err(|f| f.to_string()), said)
        };
        let asked = |path: &str| -> Vec<String> {
            let all = s.requests.lock().unwrap();
            let of = all
                .iter()
                .filter_map(|r| r.strip_prefix(&format!("{path} ")));
            of.map(|r| r.split(' ').next().unwrap().to_owned())
                .collect()
        };
        let n = whole.len();
        assert_eq!(get("/good", n, &sum), (Ok(()), vec![]), "{tool:?}");
        // (it is there: nobody is asked)
        assert_eq!(get("/good", n, &sum), (Ok(()), vec![]));
        assert_eq!(asked("/good"), ["0"], "{tool:?}");
        let agent = format!("larmorx/{}", crate::VERSION);
        assert!(s.requests.lock().unwrap()[0].ends_with(&agent), "{tool:?}");
        // a line that breaks: each try goes on where the one before ended
        let (r, said) = get("/breaks", n, &sum);
        assert_eq!(r, Ok(()), "{tool:?} {said:?}");
        assert_eq!(asked("/breaks"), ["0", "100000", "200000"], "{tool:?}");
        assert!(
            said.len() == 2 && said[0].contains("it gave 100000 bytes, not 300000"),
            "{said:?}"
        );
        // a server that refuses at first
        let (r, said) = get("/busy", n, &sum);
        assert_eq!(r, Ok(()), "{tool:?} {said:?}");
        assert!(
            said[0].contains("answers 503") && said[1].contains("answers 429"),
            "{said:?}"
        );
        // files that are not the expected one: none is kept, nor asked for twice
        std::fs::remove_file(cache.join("new").join("good.img")).unwrap();
        let wrong = "0".repeat(64);
        for (path, bytes, sum, why) in [
            ("/good", n, wrong.as_str(), "the SHA-256 of"),
            ("/good", n - 1, &sum, "gave more bytes, not 299999"),
            ("/good", n + 1, &sum, "gave 300000 bytes, not 300001"),
            ("/absent", n, &sum, "404"),
        ] {
            let before = s.requests.lock().unwrap().len();
            let (r, said) = get(path, bytes, sum);
            assert!(
                r.as_ref().is_err_and(|e| e.contains(why)),
                "{tool:?} {path} {r:?}"
            );
            assert_eq!(said, [""; 0]);
            assert_eq!(
                s.requests.lock().unwrap().len(),
                before + 1,
                "{tool:?} {path}"
            );
        }
        // a server that never gives it
        let (r, said) = get("/never", n, &sum);
        assert!(r.is_err_and(|e| e.contains("503 (asked 3 times)")) && said.len() == 2);
        let lock = |f: &String| !f.ends_with(".lock");
        let left: Vec<String> = listing(&cache.join("downloads"))
            .into_iter()
            .filter(lock)
            .collect();
        assert_eq!(left, [""; 0], "{tool:?}");
        // the line breaks each time and the server gives no parts
        let (r, _) = get("/short", n, &sum);
        assert!(
            r.as_ref()
                .is_err_and(|e| e.contains("gave 1000 bytes, not 300000")),
            "{tool:?} {r:?}"
        );
    }
}

#[test]
fn a_stopped_download_goes_on() {
    let whole = body(200_000);
    let s = server(vec![(
        "/f",
        whole.clone(),
        vec![
            Does::Breaks(50_000),
            Does::Refuses(503),
            Does::Refuses(503),
            Does::Gives,
        ],
    )]);
    let tmp = tempfile::tempdir().unwrap();
    let to = tmp.path().join("set").join("f");
    let (url, sum) = (format!("{}/f", s.url), sha256(&whole));
    let item = Item {
        url: &url,
        bytes: 200_000,
        sha256: &sum,
        to: &to,
    };
    let get = || {
        with(&[(CACHE_ENV, tmp.path())], &[], tools(), |s| {
            s.download(&item)
        })
        .0
    };
    let e = get().unwrap_err();
    assert!(e.message.contains("503") && !e.stopped, "{e}");
    assert!(!to.exists());
    // what arrived is kept, and the next call asks for the rest only
    get().unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), whole);
    let asked = s.requests.lock().unwrap();
    assert!(asked.last().unwrap().starts_with("/f 50000 "), "{asked:?}");
    drop(asked);
    // pieces of two different files: thrown away, and the file asked for in one piece
    std::fs::remove_file(&to).unwrap();
    let folder = tmp.path().join("downloads");
    let server = host(&url).replace(':', "-");
    std::fs::write(folder.join(format!("{sum}-{server}.part")), [7; 1000]).unwrap();
    get().unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), whole);
    assert_eq!(listing(&folder), [format!("{server}.lock")]);
}

#[test]
fn several_at_once_ask_one_after_the_other_and_once() {
    let whole = body(400_000);
    let s = server(vec![("/f", whole.clone(), vec![Does::Gives])]);
    let tmp = tempfile::tempdir().unwrap();
    let (url, sum) = (format!("{}/f", s.url), sha256(&whole));
    let to = tmp.path().join("f");
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                let item = Item {
                    url: &url,
                    bytes: 400_000,
                    sha256: &sum,
                    to: &to,
                };
                let vars = [(CACHE_ENV, tmp.path())];
                with(&vars, &[], tools(), |s| s.download(&item)).0.unwrap();
            });
        }
    });
    assert_eq!(std::fs::read(&to).unwrap(), whole);
    assert_eq!(s.requests.lock().unwrap().len(), 1);
}

#[test]
fn a_person_can_stop_it_and_a_server_is_given_its_pause() {
    struct Impatient(u32);
    impl Talk for Impatient {
        fn say(&mut self, _: &str) {
            self.0 += 1;
        }
        fn stop(&mut self) -> bool {
            self.0 > 0
        }
    }
    let s = server(vec![
        ("/f", vec![1], vec![Does::Refuses(503)]),
        ("/g", vec![1], vec![Does::Gives]),
    ]);
    let tmp = tempfile::tempdir().unwrap();
    let env = |n: &str| (n == CACHE_ENV).then(|| tmp.path().as_os_str().to_owned());
    let (url, to) = (format!("{}/f", s.url), tmp.path().join("f"));
    let sum = sha256(&[1]);
    let item = Item {
        url: &url,
        bytes: 1,
        sha256: &sum,
        to: &to,
    };
    let mut talk = Impatient(0);
    let mut service = Service::new(&env, &mut talk);
    service.manners = |_| Manners {
        pause: Duration::from_millis(700),
        tries: 6,
        wait: Duration::from_secs(20),
        closed: Duration::ZERO,
    };
    // (it says that it waits 20 seconds, and does not)
    assert!(service.download(&item).unwrap_err().stopped);
    // the next request, of another call, comes no sooner than the pause
    talk.0 = 0;
    let (url, to) = (format!("{}/g", s.url), tmp.path().join("g"));
    let mut service = Service::new(&env, &mut talk);
    service.manners = |_| Manners {
        pause: Duration::from_millis(700),
        tries: 1,
        wait: Duration::ZERO,
        closed: Duration::ZERO,
    };
    let start = std::time::Instant::now();
    service
        .download(&Item {
            url: &url,
            to: &to,
            ..item
        })
        .unwrap();
    assert!(
        start.elapsed() > Duration::from_millis(300),
        "{:?}",
        start.elapsed()
    );
    let m = manners("surfer.nmr.mgh.harvard.edu");
    assert_eq!((m.pause.as_secs(), m.closed.as_secs()), (10, 3600));
    let m = manners("fsl.fmrib.ox.ac.uk");
    assert!(m.pause.is_zero() && m.closed.is_zero());
}

#[test]
fn without_a_program_that_fetches() {
    let tmp = tempfile::tempdir().unwrap();
    let to = tmp.path().join("f");
    let item = Item {
        url: "https://example.invalid/f",
        bytes: 1,
        sha256: "",
        to: &to,
    };
    let none = vec![
        Tool::Curl("no-such-curl".into()),
        Tool::Wget("no-such-wget".into()),
    ];
    let e = with(&[(CACHE_ENV, tmp.path())], &[], none, |s| s.download(&item))
        .0
        .unwrap_err();
    assert!(e.message.contains("curl, wget or python3 is needed"), "{e}");
}

// ---------------------------------------------------------------- sets

/// A ustar archive of `members`, packed: a folder and another file before them, the second one's name in
/// a pax header.
fn packed(members: &[(&str, &[u8])], packing: Packing) -> Vec<u8> {
    fn member(tar: &mut Vec<u8>, name: &str, kind: u8, data: &[u8]) {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
        h[156] = kind;
        h[257..263].copy_from_slice(b"ustar\0");
        tar.extend_from_slice(&h);
        tar.extend_from_slice(data);
        tar.resize(tar.len().div_ceil(512) * 512, 0);
    }
    let mut tar = Vec::new();
    member(&mut tar, "pack/", b'5', b"");
    member(&mut tar, "pack/other", b'0', b"another file");
    for (k, (name, data)) in members.iter().enumerate() {
        if k == 1 {
            let record = format!("path={name}\n");
            let record = format!("{} {record}", record.len() + 3);
            member(&mut tar, "PaxHeader", b'x', record.as_bytes());
            member(&mut tar, "ignored", b'0', data);
        } else {
            member(&mut tar, name, b'0', data);
        }
    }
    tar.extend_from_slice(&[0u8; 1024]);
    match packing {
        Packing::Gzip => {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            e.write_all(&tar).unwrap();
            e.finish().unwrap()
        }
        Packing::Bzip2 => {
            let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
            e.write_all(&tar).unwrap();
            e.finish().unwrap()
        }
    }
}

const ONE: &[u8] = b"the first member";
const TWO: &[u8] = b"the second member's bytes";

fn sum(bytes: &[u8]) -> &'static str {
    leak(sha256(bytes))
}

/// A server and a table: two single files, a text, and two members of an archive.
fn sets(packing: Packing) -> (Server, Vec<Set>) {
    let pack = packed(&[("pack/one", ONE), ("pack/deep/two", TWO)], packing);
    let archive = (pack.len() as u64, sum(&pack));
    let s = server(vec![
        ("/a", b"a's bytes".to_vec(), vec![Does::Gives]),
        ("/b", b"b's bytes".to_vec(), vec![Does::Gives]),
        ("/pack", pack, vec![Does::Gives]),
    ]);
    let archive: &'static Archive = Box::leak(Box::new(Archive {
        name: "pack",
        url: leak(format!("{}/pack", s.url)),
        bytes: archive.0,
        sha256: archive.1,
        packing,
        whose: "the test's",
        copy_env: Some("A_COPY"),
    }));
    let url = |p: &str| Source::Url(leak(format!("{}{p}", s.url)));
    let single = vec![
        file("average/a", 9, sum(b"a's bytes"), url("/a"), None),
        file(
            "b",
            9,
            sum(b"b's bytes"),
            url("/b"),
            Some("another licence"),
        ),
        file("stamp", 5, sum(b"text\n"), Source::Text("text\n"), None),
    ];
    let members = vec![
        file(
            "subjects/one",
            16,
            sum(ONE),
            Source::Archive(archive, "pack/one"),
            None,
        ),
        file(
            "subjects/deep/two",
            25,
            sum(TWO),
            Source::Archive(archive, "pack/deep/two"),
            None,
        ),
    ];
    let set = |name, files: Vec<File>| Set {
        name,
        family: "freesurfer",
        what: "a test's files",
        owner: "the test",
        licence: "its licence",
        folder: "home",
        installed: Some(Installed {
            env: "HOME_OF_IT",
            below: "",
            exact: false,
        }),
        files: Vec::leak(files),
    };
    let table = vec![set("single", single), set("packed", members)];
    (s, table)
}

#[test]
fn a_program_finds_what_it_needs() {
    for packing in [Packing::Gzip, Packing::Bzip2] {
        let (s, table) = sets(packing);
        let tmp = tempfile::tempdir().unwrap();
        let (cache, home) = (tmp.path().join("cache"), tmp.path().join("installed"));
        std::fs::create_dir_all(home.join("average")).unwrap();
        std::fs::write(home.join("average").join("a"), "another release's").unwrap();
        let both = [(CACHE_ENV, cache.as_path()), ("HOME_OF_IT", home.as_path())];
        let need = |vars: &[(&str, &Path)], path: &str| {
            with(vars, &table, tools(), |s| s.need("freesurfer", path))
        };
        let count = || s.requests.lock().unwrap().len();
        // the installed original's file, as it is; nothing asked
        let (r, said) = need(&both, "average/a");
        assert_eq!(
            (r.unwrap(), said.len(), count()),
            (home.join("average").join("a"), 0, 0)
        );
        // it has no such file: the cache, by a download
        let (r, said) = need(&both, "b");
        assert_eq!(r.unwrap(), cache.join("home").join("b"));
        assert_eq!(said.len(), 1);
        for word in [
            "a test's files (b, 9 bytes)",
            "127.0.0.1",
            "owner: the test",
            "licence: another licence",
        ] {
            assert!(said[0].contains(word), "{said:?}");
        }
        // there now
        assert_eq!((need(&both, "b").1.len(), count()), (0, 1));
        // a file that was cut is fetched again
        std::fs::write(cache.join("home").join("b"), "b's").unwrap();
        need(&both, "b").0.unwrap();
        assert_eq!(
            std::fs::read(cache.join("home").join("b")).unwrap(),
            b"b's bytes"
        );
        // a member of the archive brings the archive's others with it
        let (r, _) = need(&both, "subjects/deep/two");
        assert_eq!(std::fs::read(r.unwrap()).unwrap(), TWO);
        let before = count();
        let (r, _) = need(&both, "subjects/one");
        assert_eq!(
            (std::fs::read(r.unwrap()).unwrap(), count()),
            (ONE.to_vec(), before)
        );
        assert_eq!(listing(&cache), ["downloads", "home"]);
        assert_eq!(listing(&cache.join("downloads")).len(), 1);
        // the whole folder, as FreeSurfer's own
        let whole = |paths: &[&str]| {
            with(&both[..1], &table, tools(), |s| {
                s.folder("freesurfer", "home", paths)
            })
            .0
        };
        assert_eq!(whole(&["stamp"]).unwrap(), cache.join("home"));
        assert_eq!(
            std::fs::read(cache.join("home").join("stamp")).unwrap(),
            b"text\n"
        );
        assert!(!cache.join("home").join("average").exists());
        assert_eq!(whole(&[]).unwrap(), cache.join("home"));
        assert!(cache.join("home").join("average").join("a").is_file());
        assert!(whole(&["nosuch"]).is_err());
    }
}

#[test]
fn an_original_whose_files_change_under_the_same_names() {
    let (s, mut table) = sets(Packing::Gzip);
    for set in &mut table {
        set.installed.as_mut().unwrap().exact = true;
    }
    let tmp = tempfile::tempdir().unwrap();
    let (cache, home) = (tmp.path().join("cache"), tmp.path().join("installed"));
    let theirs = home.join("average").join("a");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    let both = [(CACHE_ENV, cache.as_path()), ("HOME_OF_IT", home.as_path())];
    let off = [both[0], both[1], (OFFLINE_ENV, Path::new("1"))];
    let need = |vars: &[(&str, &Path)]| {
        let (r, _) = with(vars, &table, tools(), |s| s.need("freesurfer", "average/a"));
        r.map_err(|e| e.to_string())
    };
    let count = || s.requests.lock().unwrap().len();
    // the same file: taken; another one of the same size, and the empty one that stands for it: not
    std::fs::write(&theirs, "a's bytes").unwrap();
    assert_eq!((need(&both).unwrap(), count()), (theirs.clone(), 0));
    std::fs::write(&theirs, "a's BYTES").unwrap();
    let said = need(&off).unwrap_err();
    assert!(
        said.contains(&format!(
            "HOME_OF_IT {} (another version); larmorx's",
            theirs.display()
        )),
        "{said}"
    );
    assert!(!said.contains("names an installed original"), "{said}");
    std::fs::write(&theirs, "").unwrap();
    let said = need(&off).unwrap_err();
    assert!(
        said.contains(&format!("HOME_OF_IT {}; larmorx's", theirs.display())),
        "{said}"
    );
    assert_eq!(
        (need(&both).unwrap(), count()),
        (cache.join("home").join("average").join("a"), 1)
    );
    // a folder that the call names stands in the place of the variable's
    let other = tmp.path().join("other");
    std::fs::create_dir_all(other.join("average")).unwrap();
    std::fs::write(other.join("average").join("a"), "a's bytes").unwrap();
    let (r, _) = with(&both, &table, tools(), |s| {
        s.set_home(Some(other.clone()));
        s.need("freesurfer", "average/a")
    });
    assert_eq!(r.unwrap(), other.join("average").join("a"));
    // the whole original: its names are not enough
    let whole = |home: &Path| {
        let vars = [both[0], ("HOME_OF_IT", home)];
        with(&vars, &table, tools(), |s| s.installed_whole(&table[0])).0
    };
    for name in ["b", "stamp"] {
        std::fs::write(home.join(name), "").unwrap();
        let bytes = if name == "b" { "b's bytes" } else { "text\n" };
        std::fs::write(other.join(name), bytes).unwrap();
    }
    assert_eq!((whole(&home), whole(&other)), (None, Some(other.clone())));
}

#[test]
fn a_server_that_wants_pauses_is_announced() {
    fn slow(_: &str) -> Manners {
        Manners {
            pause: Duration::from_secs(20),
            ..quick("")
        }
    }
    // (twelve files at one server, which the call has not asked when it says so: the first cannot be had)
    let s = server(vec![("/0", vec![], vec![Does::Refuses(404)])]);
    let files: Vec<File> = (0..12)
        .map(|i| {
            let url = Source::Url(leak(format!("{}/{i}", s.url)));
            file(leak(i.to_string()), 1_000_000, sum(b"x"), url, None)
        })
        .collect();
    let set = Set {
        files: Vec::leak(files),
        ..sets(Packing::Gzip).1[0]
    };
    let host = host(&s.url).to_owned();
    let time = |m: &str, n: u32| {
        format!(
            "which takes {m} or more: {host} is asked {n} times, with 20 seconds between two requests, as it \
             refuses a computer that asks quickly"
        )
    };
    let tmp = tempfile::tempdir().unwrap();
    let say = |vars: &[(&str, &Path)], several: bool| {
        // (no request before this one, so that the test itself waits for nothing)
        let _ = std::fs::remove_dir_all(tmp.path().join("downloads"));
        with(vars, &[set], tools(), |s| {
            s.manners = slow;
            if several {
                s.announce(&[&set]);
            }
            s.fetch(&set).unwrap_err();
        })
        .1
    };
    let here = [(CACHE_ENV, tmp.path())];
    let said = say(&here, false);
    assert_eq!(
        said[1],
        format!("  12 MB, {}", time("4 minutes", 12)),
        "{said:?}"
    );
    assert!(said[0].starts_with("fetching a test's files (12 files, 12 MB) from "));
    // before several sets: once, first
    let said = say(&here, true);
    assert_eq!(
        said[0],
        format!("12 MB to fetch in all, {}", time("4 minutes", 12))
    );
    assert_eq!(said.iter().filter(|l| l.contains("which takes")).count(), 1);
    // what is there is not counted; a short wait is not worth a word; nor is one that never comes
    std::fs::create_dir_all(tmp.path().join("home")).unwrap();
    for i in 1..10 {
        std::fs::write(
            tmp.path().join("home").join(i.to_string()),
            vec![0; 1_000_000],
        )
        .unwrap();
    }
    assert!(say(&here, true)[0].contains("which takes a minute or more: "));
    std::fs::write(tmp.path().join("home").join("10"), vec![0; 1_000_000]).unwrap();
    assert!(!say(&here, true)[0].contains("which takes"));
    assert!(say(&[here[0], (OFFLINE_ENV, Path::new("1"))], true).is_empty());
}

#[test]
fn a_file_that_cannot_be_had_is_named_with_the_places() {
    let (s, table) = sets(Packing::Gzip);
    let tmp = tempfile::tempdir().unwrap();
    let off = [(CACHE_ENV, tmp.path()), (OFFLINE_ENV, Path::new("1"))];
    let (e, said) = with(&off, &table, tools(), |s| s.need("freesurfer", "average/a"));
    let text = e.unwrap_err().to_string();
    for word in [
        "average/a (of a test's files) was not found",
        "HOME_OF_IT (not set)",
        "larmorx's data cache",
        "LARMORX_OFFLINE is set, so nothing is downloaded",
        "`larmorx fetch single`",
        "LARMORX_DATA_DIR",
    ] {
        assert!(text.contains(word), "{word}: {text}");
    }
    assert!(said.is_empty() && s.requests.lock().unwrap().is_empty());
    let (e, _) = with(&[], &table, tools(), |s| s.need("freesurfer", "b"));
    assert!(e.unwrap_err().to_string().contains("no home folder"));
    let (e, _) = with(&off, &table, tools(), |s| s.need("freesurfer", "nosuch"));
    assert_eq!(
        e.unwrap_err().to_string(),
        "larmorx knows no file nosuch to fetch"
    );
    let env = |n: &str| (n == "FREESURFER_HOME").then(|| "/fs".into());
    let home = freesurfer_home(&[], &env, &mut |_: &str| unreachable!());
    assert_eq!(home.unwrap(), Path::new("/fs"));
}

#[test]
fn a_set_is_fetched_and_checked() {
    let (s, table) = sets(Packing::Bzip2);
    let tmp = tempfile::tempdir().unwrap();
    let vars = [(CACHE_ENV, tmp.path())];
    let home = tmp.path().join("home");
    let fetch = |k: usize| with(&vars, &table, tools(), |s| s.fetch(&table[k]));
    let states = |k: usize| -> Vec<State> {
        let r = with(&vars, &table, tools(), |s| {
            (s.check(&table[k]), s.count(&table[k]))
        });
        let states: Vec<State> = r.0.0.unwrap().into_iter().map(|(_, s)| s).collect();
        let there = states.iter().filter(|s| **s == State::Right).count();
        assert!(r.0.1 >= there);
        states
    };
    assert_eq!(states(0), [State::Absent, State::Absent, State::Absent]);
    let (r, said) = fetch(0);
    assert_eq!(r.unwrap(), home);
    assert!(
        said[0].starts_with("fetching a test's files (3 files, 23 bytes) from 127.0.0.1"),
        "{said:?}"
    );
    assert!(
        said[0].ends_with("licence: its licence; another licence"),
        "{said:?}"
    );
    assert_eq!(
        said[1..],
        [
            "  1/3 average/a (9 bytes)",
            "  2/3 b (9 bytes)",
            "  3/3 stamp (5 bytes)"
        ]
    );
    let (r, said) = fetch(1);
    r.unwrap();
    assert!(said.len() == 1 && said[0].contains("(pack, "), "{said:?}");
    for k in [0, 1] {
        assert!(states(k).iter().all(|s| *s == State::Right));
        assert!(fetch(k).1.is_empty());
    }
    // what lies there, whose it is and where it came from
    let list = std::fs::read_to_string(home.join("MANIFEST.tsv")).unwrap();
    assert_eq!(list.lines().count(), 6);
    let b = list.lines().find(|l| l.starts_with("b\t9\t")).unwrap();
    assert!(
        b.contains("\tthe test\tanother licence\thttp://127.0.0.1"),
        "{b}"
    );
    // a damaged file, of the right size too, is seen and fetched again: that one only
    std::fs::write(home.join("b"), "b's bytEs").unwrap();
    std::fs::write(home.join("subjects").join("one"), "the").unwrap();
    assert!(matches!(&states(0)[1], State::Damaged(why) if why.starts_with("its SHA-256 is")));
    assert!(matches!(&states(1)[0], State::Damaged(why) if why == "3 bytes, not 16"));
    let before = s.requests.lock().unwrap().len();
    fetch(0).0.unwrap();
    fetch(1).0.unwrap();
    assert_eq!(s.requests.lock().unwrap().len(), before + 2);
    assert!(
        [0, 1]
            .iter()
            .all(|k| states(*k).iter().all(|s| *s == State::Right))
    );
    let names = |word: &str| with(&vars, &table, vec![], |s| s.named(word).len()).0;
    assert_eq!(
        [
            names("all"),
            names("freesurfer"),
            names("single"),
            names("x")
        ],
        [2, 2, 1, 0]
    );
}

#[test]
fn an_archive_that_is_not_the_expected_one() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("p");
    let bytes = packed(&[("pack/one", ONE)], Packing::Gzip);
    std::fs::write(&path, &bytes).unwrap();
    let archive = Archive {
        name: "p",
        whose: "the test's",
        url: "",
        bytes: bytes.len() as u64,
        sha256: sum(&bytes),
        packing: Packing::Gzip,
        copy_env: None,
    };
    check_archive(&path, &archive).unwrap();
    let e = check_archive(
        &path,
        &Archive {
            bytes: 3,
            ..archive
        },
    )
    .unwrap_err();
    assert!(e.contains("the test's has 3: not the test's p"), "{e}");
    let e = check_archive(
        &path,
        &Archive {
            sha256: sum(ONE),
            ..archive
        },
    )
    .unwrap_err();
    assert!(e.contains("is damaged or another file"), "{e}");
    let to = tmp.path().join("out");
    let take = |member: &str, bytes: u64, sum: &str| {
        let wanted = [Wanted {
            member,
            bytes,
            sha256: sum,
            to: to.clone(),
        }];
        extract(&path, &archive, &wanted)
    };
    let e = take("pack/one", 3, sum(ONE)).unwrap_err();
    assert!(e.contains("16 bytes, the test's has 3"), "{e}");
    let e = take("pack/one", 16, sum(TWO)).unwrap_err();
    assert!(e.contains("is not the test's file (SHA-256"), "{e}");
    let e = take("pack/three", 16, sum(ONE)).unwrap_err();
    assert!(e.contains("holds no pack/three"), "{e}");
    assert!(!to.exists());
    take("pack/one", 16, sum(ONE)).unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), ONE);
}

#[test]
fn an_archive_from_a_copy() {
    let (s, table) = sets(Packing::Gzip);
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("a copy");
    std::fs::write(
        &copy,
        packed(&[("pack/one", ONE), ("pack/deep/two", TWO)], Packing::Gzip),
    )
    .unwrap();
    let cache = tmp.path().join("cache");
    // (without a network, too)
    let vars = [
        (CACHE_ENV, cache.as_path()),
        ("A_COPY", copy.as_path()),
        (OFFLINE_ENV, Path::new("1")),
    ];
    let (r, said) = with(&vars, &table, tools(), |s| s.fetch(&table[1]));
    assert_eq!(
        std::fs::read(r.unwrap().join("subjects").join("one")).unwrap(),
        ONE
    );
    assert_eq!(said, [""; 0]);
    // the call's own word wins; a file:// address is a file
    let other = format!("file://{}", tmp.path().join("nosuch").display());
    std::fs::remove_dir_all(&cache).unwrap();
    let (r, _) = with(&vars, &table, tools(), |s| {
        s.fetch_from(&table[1], Some(&other))
    });
    assert!(r.unwrap_err().message.contains("nosuch cannot be read"));
    assert!(s.requests.lock().unwrap().is_empty());
}

#[test]
fn files_that_a_caller_names() {
    let (s, table) = sets(Packing::Gzip);
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("home");
    let named = to_fetch(Box::leak(Box::new(table[0])), &folder, |f| f.path != "b");
    // (a text has no address)
    assert_eq!(
        named.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["a"]
    );
    let missing = format!("{}/nosuch", s.url);
    let files = [
        (
            named[0].name.as_str(),
            named[0].url.as_str(),
            9,
            named[0].sha256,
        ),
        ("c", missing.as_str(), 9, named[0].sha256),
    ];
    let vars = [(CACHE_ENV, tmp.path())];
    let (r, said) = with(&vars, &table, tools(), |s| {
        s.files("the files", &folder, &files)
    });
    let (k, e) = r.unwrap_err();
    assert!(k == 1 && e.message.contains("404"), "{e}");
    assert_eq!(listing(&folder), ["a"]);
    let first = format!("fetching the files (a, 9 bytes) from {}/a into", s.url);
    assert!(
        said[0].starts_with(&first) && said[0].ends_with("; owner: the test; licence: its licence"),
        "{said:?}"
    );
}

/// (Windows drops a connection to a closed port, where the other systems refuse it.)
#[cfg(unix)]
#[test]
fn a_server_that_shuts_us_out_is_left_alone() {
    let whole = body(1000);
    let sum = sha256(&whole);
    for tool in each_tool() {
        let tmp = tempfile::tempdir().unwrap();
        let to = tmp.path().join("set").join("f");
        // (a port that was open a moment ago)
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = closed.local_addr().unwrap();
        drop(closed);
        let url = format!("http://{at}/f");
        let item = Item {
            url: &url,
            bytes: 1000,
            sha256: &sum,
            to: &to,
        };
        let get = |manners: fn(&str) -> Manners| {
            let vars = [(CACHE_ENV, tmp.path())];
            let (r, said) = with(&vars, &[], vec![tool.clone()], |s| {
                s.manners = manners;
                s.download(&item)
            });
            (r.map_err(|e| e.message), said.len())
        };
        // most servers: asked again as after any other failure
        let (r, said) = get(quick);
        assert!(
            r.is_err_and(|e| e.contains("(asked 3 times)")) && said == 2,
            "{tool:?}"
        );
        // one that shuts a computer out: asked once, then not at all, whoever calls
        std::fs::remove_dir_all(tmp.path().join("downloads")).unwrap();
        let strict = |_: &str| Manners {
            closed: Duration::from_secs(1800),
            ..quick("")
        };
        let (r, said) = get(strict);
        let e = r.unwrap_err();
        assert!(
            e.contains("refuses this computer") && e.contains("in 30 minutes or later"),
            "{tool:?} {e}"
        );
        assert_eq!(said, 0);
        // (it would answer now)
        let listener = TcpListener::bind(at).unwrap();
        let seen = Requests::default();
        let answers = vec![("/f", whole.clone(), vec![Does::Gives])];
        let requests = seen.clone();
        std::thread::spawn(move || {
            let mut count = HashMap::new();
            for stream in listener.incoming().flatten() {
                let _ = answer(stream, &answers, &mut count, &requests);
            }
        });
        let e = get(strict).0.unwrap_err();
        assert!(
            e.contains("left alone for 30 minutes more") && e.contains(".lock"),
            "{e}"
        );
        assert!(seen.lock().unwrap().is_empty());
        // half an hour later
        let lock = tmp
            .path()
            .join("downloads")
            .join(format!("127.0.0.1-{}.lock", at.port()));
        let file = std::fs::File::options().write(true).open(&lock).unwrap();
        file.set_modified(std::time::SystemTime::now() - Duration::from_secs(1801))
            .unwrap();
        assert_eq!(get(strict), (Ok(()), 0), "{tool:?}");
        assert_eq!(std::fs::read(&lock).unwrap(), b"asked");
    }
}
