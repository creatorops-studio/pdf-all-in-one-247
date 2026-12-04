# Spike C — scratch

Supporting evidence for the egui RTL verification spike. The full
report is `docs/spike-c-egui-rtl.md`; the tests are
`crates/app/tests/kittest_rtl.rs`.

## Files here

- `xvfb-home-ar.png` — real eframe window under Xvfb, `--lang ar`,
  1280x800. Matches the kittest screenshot `docs/spike-c-home-ar.png`
  (the mouse cursor happens to sit over the JPG-to-PDF card).
- `xvfb-merge-ar.png` — real eframe window under Xvfb,
  `--lang ar --tool merge`, 1280x800. Same layout as
  `docs/spike-c-merge-ar.png`, but with zero files loaded (the
  binary has no fake files; the kittest version adds two), so the
  Run button is disabled and the Arabic "needs at least 2 files"
  notice shows at the bottom.

Both grabs were taken with `ffmpeg -f x11grab` from an Xvfb server
at 1280x800x24, software GL (llvmpipe). No panic, no tofu, Arabic
shaped correctly in the real window — the kittest headless
rendering matches the real window.
