<!--
  Thanks for the pull request. Keep it scoped to one change.

  Before you submit:
    - Run `cargo xtask check` (fmt + Clippy + tests + production check).
    - Add an entry under [Unreleased] in CHANGELOG.md when behaviour changes.
    - Never include a Discord token, credentials, private message content, or a raw capture.
-->

## Summary

<!-- What was broken or missing, and what does this change make true? Link the issue if there is one. -->

Closes #

## Type of change

- [ ] Bug fix
- [ ] New feature or plugin
- [ ] UI, theme, or motion change
- [ ] Performance
- [ ] Build, packaging, or release
- [ ] Documentation or CI

## Verification

<!-- Commands you actually ran, and what they printed. Do not paste a command you skipped. -->

```text
cargo xtask check
```

Tested on:

| Platform | Version | Notes |
| --- | --- | --- |
| | | |

## Before / after

<!-- Visible changes need both images, captured from a real build. Delete this section if the
     change is not visible. Local file paths are not images in a pull request. -->

| Before | After |
| --- | --- |
| | |

## Performance

<!-- Runtime changes: compare the same workload, revision, features, warmup, and sample count.
     Report limits separately from measurements. Delete if this touches no runtime path. -->

| Metric / method | Baseline | After | Delta |
| --- | --- | --- | --- |
| | | | |

## Risks and known gaps

<!-- Migrations, new dependencies, protocol assumptions, untested platforms, pending checks.
     Delete if there is nothing to disclose. -->

## Checklist

- [ ] `cargo xtask check` passes locally.
- [ ] New user-facing strings are in every locale catalog in `crates/ui/locales`.
- [ ] `CHANGELOG.md` has an entry under `[Unreleased]` for user-visible behaviour.
- [ ] No token, credential, private message, or raw capture is included in the diff or attachments.

<!--
  By opening this pull request you confirm you have the right to contribute the code under
  MIT OR Apache-2.0, and that third-party code, fonts, sounds, and artwork keep their original
  license and are listed in THIRD_PARTY_NOTICES.md.
-->
