
### unkernel-default.jsonl  label=uk-default  runs ok=30/30  accel=none (wasm: kernel native-wasm on V8, user code on kwemu aarch64 interpreter/JIT)  guest=aarch64
host: Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz | 12 logical | 24576 MiB | node v26.15.0 unkernel 0.3.0-261208-e33fa0c
| metric | median / p95 / stdev |
|---|---|
| boot: spawn -> first prompt (ms) | 525 / 538 / 6 |
| first command round trip after prompt (ms) | 25.0 / 25.4 / 0.5 |
| RSS after boot (MiB) | 216 / 223 / 5 |
| RSS after workloads (MiB) | 216 / 223 / 5 |
| peak RSS over lifetime (MiB, wait4) | n/a |
| idle CPU, % of one core (8-10 s window) | 0.37 / 0.50 / 0.06 |
| idle CPU, % of whole host (12 logical) | 0.031 / 0.041 / 0.005 |
| cmd RTT hot, median per run (ms) | 23.15 / 23.31 / 0.26 |
| cmd RTT after 150 ms idle, median per run (ms) | 22.71 / 22.97 / 0.21 |
| cmd RTT after 150 ms idle, p95 per run (ms) | 23.39 / 23.51 / 0.17 |
| 1-char echo after 150 ms idle, median per run (ms) | 0.39 / 0.40 / 0.03 |
| spawn fork+exec+wait of /bin/true (us/op, n=500) | 994 / 1023 / 21 |
| spawn fork+exit+wait, no exec (us/op, n=1000) | 420 / 430 / 7 |
| gzip -c of 1.29 MB text (ms) | 1066 / 1091 / 15 |
| gunzip -c | md5sum (ms) | 167 / 169 / 22 |
| 300 small file create + cat + rm (ms) | 100 / 104 / 2 |
| shutdown: poweroff -> process exit (ms) | 269 / 271 / 1 |

integrity: gz bytes [('428472',)]; input md5 [('0e10426a1d5bddffcef02f1345787128',)]; roundtrip md5 [('0e10426a1d5bddffcef02f1345787128',)]

### unkernel-mem512.jsonl  label=uk-mem512  runs ok=30/30  accel=none (wasm: kernel native-wasm on V8, user code on kwemu aarch64 interpreter/JIT)  guest=aarch64
host: Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz | 12 logical | 24576 MiB | node v26.15.0 unkernel 0.3.0-261208-e33fa0c
| metric | median / p95 / stdev |
|---|---|
| boot: spawn -> first prompt (ms) | 510 / 524 / 9 |
| first command round trip after prompt (ms) | 23.9 / 25.1 / 0.6 |
| RSS after boot (MiB) | 193 / 199 / 5 |
| RSS after workloads (MiB) | 208 / 216 / 5 |
| peak RSS over lifetime (MiB, wait4) | 215 / 223 / 5 |
| idle CPU, % of one core (8-10 s window) | 0.50 / 0.50 / 0.08 |
| idle CPU, % of whole host (12 logical) | 0.041 / 0.041 / 0.006 |
| cmd RTT hot, median per run (ms) | 22.63 / 23.43 / 0.47 |
| cmd RTT after 150 ms idle, median per run (ms) | 22.29 / 22.91 / 0.46 |
| cmd RTT after 150 ms idle, p95 per run (ms) | 22.87 / 23.54 / 0.51 |
| 1-char echo after 150 ms idle, median per run (ms) | 0.41 / 0.43 / 0.01 |
| spawn fork+exec+wait of /bin/true (us/op, n=500) | 988 / 1055 / 42 |
| spawn fork+exit+wait, no exec (us/op, n=1000) | 412 / 432 / 9 |
| gzip -c of 1.29 MB text (ms) | 1061 / 1113 / 24 |
| gunzip -c | md5sum (ms) | 166 / 173 / 4 |
| 300 small file create + cat + rm (ms) | 100 / 104 / 2 |
| shutdown: poweroff -> process exit (ms) | 269 / 270 / 1 |

integrity: gz bytes [('428472',)]; input md5 [('0e10426a1d5bddffcef02f1345787128',)]; roundtrip md5 [('0e10426a1d5bddffcef02f1345787128',)]

### aizo-tcg-512M.jsonl  label=tcg-512M  runs ok=30/30  accel=tcg  guest=x86_64
host: Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz | 12 logical | 24576 MiB | QEMU emulator version 11.1.4
| metric | median / p95 / stdev |
|---|---|
| boot: spawn -> first prompt (ms) | 2479 / 2563 / 39 |
| first command round trip after prompt (ms) | 33.8 / 39.7 / 2.7 |
| RSS after boot (MiB) | 139 / 140 / 1 |
| RSS after workloads (MiB) | 144 / 145 / 1 |
| peak RSS over lifetime (MiB, wait4) | n/a |
| idle CPU, % of one core (8-10 s window) | 0.25 / 1.74 / 0.73 |
| idle CPU, % of whole host (12 logical) | 0.021 / 0.145 / 0.061 |
| cmd RTT hot, median per run (ms) | 1.61 / 1.80 / 0.23 |
| cmd RTT after 150 ms idle, median per run (ms) | 27.70 / 30.29 / 2.46 |
| cmd RTT after 150 ms idle, p95 per run (ms) | 31.19 / 32.03 / 3.30 |
| 1-char echo after 150 ms idle, median per run (ms) | 7.26 / 8.39 / 0.97 |
| spawn fork+exec+wait of /bin/true (us/op, n=500) | 5208 / 5336 / 92 |
| spawn fork+exit+wait, no exec (us/op, n=1000) | 2209 / 2245 / 21 |
| gzip -c of 1.29 MB text (ms) | 329 / 411 / 32 |
| gunzip -c | md5sum (ms) | 108 / 116 / 5 |
| 300 small file create + cat + rm (ms) | 192 / 198 / 4 |
| shutdown: poweroff -> process exit (ms) | 2087 / 2104 / 9 |

integrity: gz bytes [('428472',)]; input md5 [('0e10426a1d5bddffcef02f1345787128',)]; roundtrip md5 [('0e10426a1d5bddffcef02f1345787128',)]
