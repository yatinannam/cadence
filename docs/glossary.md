# Glossary

| Term | Meaning |
|---|---|
| **Host** | The device that captures audio and serves receivers. v0.1: a Windows laptop running `cadence-cli`. |
| **Receiver** | A device that plays the stream. v0.1: a browser tab. |
| **Frame** | One unit of audio on the wire: a 28-byte header plus 20 ms of audio (960 samples per channel at 48 kHz). Also called a chunk. |
| **`play_at_us`** | The host-clock time, in µs, at which a frame's first sample must be heard. |
| **Host clock** | The host's monotonic microsecond clock. Arbitrary epoch. Not wall-clock time. |
| **Offset** | `host_time − receiver_time`, estimated by clock sync. |
| **RTT** | Round-trip time of a ping/pong, excluding host processing time. |
| **Buffer (`buffer_ms`)** | How far ahead of capture the host schedules playback. Default 250 ms. It absorbs network jitter. |
| **Jitter** | Variation in network delay from one packet to the next. |
| **Jitter buffer** | The receiver's queue of frames waiting for their play time. |
| **Underrun** | A frame was needed for playback but had not arrived. |
| **Late drop** | A frame arrived after its play time and was discarded. |
| **Drift** | Two clocks running at slightly different rates, so their difference grows over time. |
| **Loopback capture** | Recording what a device is playing (the system mix), instead of a microphone. |
| **Process loopback** | Windows loopback capture of a single application's audio (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`). |
| **Endpoint** | A Windows audio device as the OS sees it, such as "Speakers" or "Headphones". |
| **Secure context** | A page served over HTTPS (or from `localhost`). Browsers enable some APIs only there. Cadence receivers on `http://<lan-ip>` are not a secure context. |
| **Output latency** | Time from when Web Audio renders a sample to when the speaker plays it. Large for Bluetooth. |
| **Delay offset** | Per-device correction set by `set_delay_offset`. Positive = play later. |
| **Host-plays-ahead problem** | The host's speakers play the original audio immediately, while receivers play it `buffer_ms` later, which causes an echo. See [host-audio.md](host-audio.md). |
| **Spike** | A small throwaway experiment that answers one question about an API before the design depends on it. |
