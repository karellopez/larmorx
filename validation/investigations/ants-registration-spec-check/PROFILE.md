# Where `antsRegistration` spends its time, and what a change of its method does

**Closed to the clean room of `antsRegistration`**, as this whole folder (it prints ANTs' own names and changes larmorx's port of it; `docs/porting-guide.md` §1). The results, without the names, are in `specs/antsRegistration.md`, sections 6.1 and 6.3.

- `sampler.c`, `parts.py`: a sampling profiler that needs no administrator rights (`perf` is closed on this machine). The library, preloaded, notes about 250 times per second of CPU time where the program stands; `parts.py` adds the places up by function.

      gcc -O2 -shared -fPIC -o <scratch>/sampler.so sampler.c
      SAMPLER_OUT=<scratch>/s.txt python -P ../ants-registration-compare/compare.py run norm-ds000228 --tag ants-t4-s2 --seed 2 --preload <scratch>/sampler.so
      python -P parts.py <scratch>/s.txt --top 40

- `trial_patch.py`: changes a **copy** of larmorx's sources (never the checkout) into a program that prints the seconds of each part of a SyN iteration and the passes of its inversions (`TRIAL=report`), or leaves out the second inversion (`one-inverse`), or carries both to exactness (`exact-inverse`).

      git archive HEAD Cargo.toml Cargo.lock rust-toolchain.toml crates | tar x -C <scratch>/exp
      python -P trial_patch.py <scratch>/exp
      (cd <scratch>/exp && cargo build --release --locked -p larmorx-ants --example reg)
      python -P ../ants-registration-compare/compare.py run norm-ds000228 --tag one-inverse \
          --program 'env LARMORX_UPSTREAM_DEFECTS=reproduce TRIAL=report,one-inverse <scratch>/exp/target/release/examples/reg'

- `levels.py`: iterations, seconds and values per stage and level from a verbose log.
