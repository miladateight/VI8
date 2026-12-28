# Security

Found something that could harm the people who use VI8, such as a way to make its updater install something else? Please do not open a public issue. Report it under **[Security → Report a vulnerability](https://github.com/miladateight/VI8/security/advisories/new)**.

Only the newest release gets fixes.

**What VI8 does on the network:** it asks GitHub for new versions of itself, fetches the runtimes you allow (each checked against a fixed SHA-256 sum), the benchmark when you first use it, and updates of mods you installed. It has no telemetry, and it refuses the title's connections to the outside.
