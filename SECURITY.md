# Security

Makase changes settings on your desktop from typed text, so a way to make it run something outside its allowlist is a security bug.

Report one privately through [GitHub's vulnerability reporting](https://github.com/itsthecsguy/makase/security/advisories/new). Please do not open a public issue for it. Include the request you typed, the plan Makase printed and the output of `makase doctor`.

Things worth reporting:

- A request that makes `makase ask` print a plan for a command, a keybinding target or a setting that is not in `makase policy`.
- A way to get text from a request into a shell, a Lua file or a config file unescaped.
- A model download that passes without matching the pinned SHA-256.

A request that picks the wrong allowed action is a model miss. Open a normal issue for those.
