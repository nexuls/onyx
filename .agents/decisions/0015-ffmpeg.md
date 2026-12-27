# 0015: Films and music through the installed ffmpeg

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

The player (PLY-01 to PLY-10) shall play every common format. GPUI takes video surfaces only on Apple systems, so every picture has to be uploaded.

## Decision

- **We run the program `ffmpeg`,** as we do with git ([0011](0011-installed-git.md)). One process writes raw pictures into a pipe, and another one the sound. Without it, films open with the usual app.
- **Sound goes out through `cpal`** (Apache). What was heard is the clock for the pictures.
- **Pictures are asked for at the size they are shown,** never larger.
- The file is handed over opened, as standard input (`-protocol_whitelist fd -fd 0 -i fd:`). Jumping works with that.

## Measured

- **Uploading and drawing** a new picture costs 3.7 ms at 1080p, 7 ms at 1440p and 14 ms at 4K, on both graphics cards. A picture at 60 a second has 16.7 ms.
- **Decoding** is faster than playing up to 4K at 30, see the [plan](../plans/m7-preview.md#measured).
- **Sound and picture** did not drift, and the sound never ran dry. The distance was about ±27 ms, which is what the display used for the trial allows with its 21 pictures a second.
- **Jumps** took 0.2 to 0.3 s at 1080p and 0.3 to 0.8 s at 4K. With `-hwaccel auto` they took up to 1.2 s.

- **On the real screen** (144 Hz, tried by the user on 2026-12-27) a film with 1080p at 60 played as in VLC. Of 1326 pictures none was dropped, the picture was 2 to 13 ms before the sound, and jumps took 0.2 s.
- **Rare hitches** were seen there: a picture stayed for four refreshes (27.7 ms) instead of two or three. The sound card tells its position with errors of up to 14 ms. Calculated with its real numbers, the raw clock makes three such hitches in 19 s, and a smoothed one none.

## Consequences

- The clock has to be smoothed. Each report of the sound card corrects it by only a small part (2 % in the calculation), except after a jump.
- Pictures at 60 a second on 144 Hz stay for two or three refreshes in turn. No player can avoid that without changing the refresh rate.
- 4K in full size takes too much of the UI thread for a fast screen. On a 4K monitor in full screen the picture may have to be 1440p.
- Decoding with the graphics card saves work but makes jumps slower. Start with the processor, and use the card for large films only.
- Starting a stream of `cpal` reports errors now and then. Keep one open and feed it anew after a jump.

- **Two processes** instead of one with two pipes, which was decided first (changed on 2026-12-27 while building): in one, the slower reader stops the other, and every change of size or sound track would interrupt both. The file is read twice, which cost nothing that could be measured.
- **Times of pictures are rounded** in many files. A jump goes a third of a picture before the wanted one, or it could be missed.

## Alternatives

- **GStreamer:** a player with clock and sound, under the LGPL. The way out if films are not smooth.
- **Linking the libraries of FFmpeg:** their interface changes with each major version, and the license depends on the build.
