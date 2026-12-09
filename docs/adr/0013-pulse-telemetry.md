# ADR 0013 — AiZO Pulse v0
Real /proc-derived metrics only; no estimates; overlapping metrics are not summed (guest and host reported separately). Event-driven heartbeat (5 s),
SIGUSR1 for on-demand sample (≤1 Hz). Output `/run/aizo/pulse.json` (atomic rename). Own overhead is exported (rss_kb, cpu_ticks) and benchmarked
(`pulse-off-1280x800` vs `res-1280x800`: no measurable CPU difference at n=5 under TCG). Host-side footprint comes from the bench/host tooling, not from the guest.
