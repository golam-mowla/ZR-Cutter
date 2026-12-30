# Release v2.1.0

Code and version numbers are already updated. Remaining work:

1. Show `git status` and `git diff`. Stop if unrelated files changed.
2. Run `npm install`, then `npm run tauri build`. Fix only real errors and report the changes.
3. STOP. Let the owner test the built app. Do not commit or push yet.
4. After the owner says "release": commit, push the current branch, then create and push tag `v2.1.0`.
5. Check that the "Release" workflow succeeds and the release has a `-setup.exe` file.

Note: pushing the tag makes a public release (not a draft), and users get an update popup.
