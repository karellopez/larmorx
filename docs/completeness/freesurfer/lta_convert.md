# lta_convert, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | lta_convert.cpp | same | `lta_convert --inlta r.lta --outfsl o.mat` | same |  |

## Options (41 of 41)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `--inlta` (word) | lta_convert.cpp:1115 | same | `lta_convert --inlta r.lta --outfsl o.mat` | same |  |
| `--regheader` | lta_convert.cpp:1122 | same | `lta_convert --regheader --trg obl.mgz --outniftyreg o.nr.txt` | same |  |
| `--infsl` (word) | lta_convert.cpp:1130 | same | `lta_convert --infsl fslrot.mat --src s.nii --trg t.nii --outlta o.lta` | same |  |
| `--inmni` (word) | lta_convert.cpp:1137 | same | `lta_convert --inmni t.xfm --outlta o.lta --src s.mgz --trg t.mgz` | same |  |
| `--inxfm` (word) | lta_convert.cpp:1137 | same | `lta_convert --inxfm t.xfm --src t.mgz --trg s.nii --outras o.ras.txt` | same |  |
| `--inreg` (word) | lta_convert.cpp:1144 | same | `lta_convert --inreg r.dat --outlta o.lta --src s.mgz --trg t.mgz` | same |  |
| `--subject` (word) | lta_convert.cpp:1151 | same | `lta_convert --trg s.nii --subject x --src U.MGZ --outvox o.vox.txt --inlta v.lta` | same |  |
| `--sqrt` | lta_convert.cpp:1157 | same | `lta_convert --regheader --src d45.mgz --sqrt --outras o.ras.txt` | same |  |
| `--inniftyreg` (word) | lta_convert.cpp:1164 | same | `lta_convert --inniftyreg nr.txt --outlta o.lta --src s.mgz --trg t.mgz` | same |  |
| `--inras` (word) | lta_convert.cpp:1164 | same | `lta_convert --src t.nii --trg d45.mgz --inras nr.txt --outlps o.lps.txt` | same |  |
| `--inniftyreg2d` (word) | lta_convert.cpp:1172 | same | `lta_convert --inniftyreg2d nr.txt --outlta o.lta --src s.mgz --trg t.mgz` | same |  |
| `--initk` (word) | lta_convert.cpp:1180 | same | `lta_convert --initk itk_rn.txt --outlta o.lta --src s.mgz --trg t.mgz` | same |  |
| `--inlps` (word) | lta_convert.cpp:1180 | same | `lta_convert --inlps itk_r.txt --src s.mgz --trg obl.mgz --outras o.ras.txt` | same |  |
| `--invox` (word) | lta_convert.cpp:1188 | same | `lta_convert --invox voxsing.txt --outlta o.lta --src s.mgz --trg t.mgz` | same |  |
| `--outlta` (word) | lta_convert.cpp:1195 | same | `lta_convert --inlta identity.nofile --outlta o.lta` | same |  |
| `--outfsl` (word) | lta_convert.cpp:1201 | same | `lta_convert --inlta r.lta --outfsl o.mat` | same |  |
| `--outmni` (word) | lta_convert.cpp:1207 | same | `lta_convert --inmni t.xfm --outmni o.xfm --src s.mgz --trg t.mgz` | same |  |
| `--outreg` (word) | lta_convert.cpp:1213 | same | `lta_convert --inlta r.lta --outreg o.dat` | same |  |
| `--outniftyreg` (word) | lta_convert.cpp:1219 | same | `lta_convert --regheader --trg obl.mgz --outniftyreg o.nr.txt` | same |  |
| `--outras` (word) | lta_convert.cpp:1219 | same | `lta_convert --inlta nogeom.lta --outras o.ras.txt --trg t.nii` | same |  |
| `--outitk` (word) | lta_convert.cpp:1226 | same | `lta_convert --inlta register.lta --outitk x.txt` | same |  |
| `--outlps` (word) | lta_convert.cpp:1226 | same | `lta_convert --src t.nii --trg d45.mgz --inras nr.txt --outlps o.lps.txt` | same |  |
| `--outvox` (word) | lta_convert.cpp:1233 | same | `lta_convert --inlta r.lta --outvox o.vox.txt --src s.mgz --trg t.mgz` | same |  |
| `--src` (word) | lta_convert.cpp:1239 | same | `lta_convert --inlps itk_r.txt --src s.mgz --trg obl.mgz --outras o.ras.txt` | same |  |
| `--srcconform` | lta_convert.cpp:1245 | same | `lta_convert --src t.nii --inniftyreg nr.txt --srcconform --trg obl.mgz --outlta o.lta` | same |  |
| `--srcconform-dc` | lta_convert.cpp:1250 | same | `lta_convert --inlta identity.nofile --src obl.mgz --trg big.mgz --outlta o.lta --srcconform-dc` | same |  |
| `--srcconform-min` | lta_convert.cpp:1256 | same | `lta_convert --inlps itk_r.txt --src t.mgz --trg bad.mgz --srcconform-min --outras o.ras.txt` | same |  |
| `--srcconform-size` | lta_convert.cpp:1262 | same | `lta_convert --inlta identity.nofile --src d45.mgz --trg bad.mgz --outlta o.lta --srcconform-size 0.5` | same |  |
| `--srcupsample` (int) | lta_convert.cpp:1268 | same | `lta_convert --trg s.mgz --outitk o.itk.txt --src big.mgz --srcupsample 2 -INNIFTYREG2D nr.txt` | same |  |
| `--srcdownsample` (int) | lta_convert.cpp:1275 | same | `lta_convert -initk itk_mo.txt --src U.MGZ --trg obl.mgz --srcdownsample 2 --outitk o.itk.txt` | same |  |
| `--trg` (word) | lta_convert.cpp:1282 | same | `lta_convert --regheader --trg obl.mgz --outniftyreg o.nr.txt` | same |  |
| `--trgconform` | lta_convert.cpp:1288 | same | `lta_convert --inlta identity.nofile --src d45.mgz --trg bad.mgz --outlta o.lta --trgconform` | same |  |
| `--trgconform-dc` | lta_convert.cpp:1293 | same | `lta_convert --inlta identity.nofile --src s.mgz --trg t.mgz --outlta o.lta --trgconform-dc` | same |  |
| `--trgconform-min` | lta_convert.cpp:1299 | same | `lta_convert --inlta identity.nofile --src obl.mgz --trg big.mgz --outlta o.lta --trgconform-min` | same |  |
| `--trgconform-size` | lta_convert.cpp:1305 | same | `lta_convert --inlta identity.nofile --src obl.mgz --trg big.mgz --outlta o.lta --trgconform-size 1.5 --outitk o.itk.txt` | same |  |
| `--trgupsample` (int) | lta_convert.cpp:1311 | same | `lta_convert --inlta sub/identity.nofile --trgupsample 2 --outniftyreg o.nr.txt --trg t.nii --src d45.mgz` | same |  |
| `--trgdownsample` (int) | lta_convert.cpp:1318 | same | `lta_convert --inlta identity.nofile --src s.mgz --trg t.mgz --outlta o.lta --trgdownsample 5` | same |  |
| `--ltavox2vox` | lta_convert.cpp:1325 | same | `lta_convert --infsl identity.nofile --src s.nii --trg bad.mgz --ltavox2vox -outfsl o.mat` | same |  |
| `--ltatkreg` | lta_convert.cpp:1330 | same | `lta_convert --invox voxsing.txt --src t.nii --trg t.nii --ltatkreg --outfsl o.mat` | same |  |
| `--invert` | lta_convert.cpp:1335 | same | `lta_convert --inlta rawavg2orig.lta --outlta orig2rawavg.lta --invert` | same |  |
| `--help` | lta_convert.cpp:1340 | same | `lta_convert --help` (prints and stops) | same |  |
