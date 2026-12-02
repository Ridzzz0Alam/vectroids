# CLAUDE.md — vectroids

@AGENTS.md

## Claude-specific notes
All rules, commands, guard rails and conventions are in AGENTS.md (imported above) and shared with
Kimi Code, GLM and DeepSeek. This section only adds what's specific to Claude.

- You may take **[Hard]** and **[Light]** tasks (same as Kimi Code). The user decides which agent
  does which task. Prefer [Hard] tasks; leave [Light] ones for cheaper models unless asked.
- Before starting, check the PLAN.md Progress Log: another agent may have finished or changed
  something since your last session.
- **Token discipline:** read only the relevant PLAN.md phase (grep / line ranges); don't re-read files
  you just edited; don't print whole files in replies; iterate with filtered tests
  (`cargo test -p vectroids-core <filter>`).
- If Context7 is available, use it for Ratatui / crossterm / Dioxus API questions.