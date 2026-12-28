# Benchmarks

Measured on 2026-12-28: MacBook with an M3 Pro, macOS 27.3, plugged in, release build. Medians.
Times change from one computer to another, so run them on yours.

A frame of 1,000 characters, up to sending them to the GPU. The GPU's own drawing isn't in it:

```sh
cargo bench -p tween2d_bevy --bench clips
cargo bench -p tween2d_bevy --bench show_hide
```

| Animation only, 30 bones each | |
|---|---|
| Nothing plays | 0.14 ms |
| A clip each | 0.24 ms |
| Two clips mixed each | 0.26 ms |
| A clip and a layer each | 0.26 ms |

| Animated, dressed, on screen and sent to the GPU, 29 bones and 51 meshes each | |
|---|---|
| No one swaps a slot | 0.52 ms |
| All 1,000 swap a slot in the same frame | 0.51 ms |

At 60 frames a second, a frame has 16.7 ms.
