<div align="center">

<img src=".github/resources/banner.png" width="100%" alt="slot. A bespoke, Game Boy-centric frontend for the Anbernic RG SP.">

</div>

# slot, with music

[slot](https://github.com/slot-cfw/slot) is Brandon Kowalski's bespoke, Game Boy-centric
frontend for the Anbernic RG SP. This is [Majirefy's fork](https://github.com/Majirefy/slot) of
[pvaibhav's fork](https://github.com/pvaibhav/slot), with a music and audiobook player built in:
[mute](https://github.com/Majirefy/mute-player).
Everything else, what slot does, setting it up, supported devices and the guide at
[slot-cfw.fyi](https://slot-cfw.fyi), is as upstream documents it: see
[pvaibhav's README](https://github.com/pvaibhav/slot) and [Brandon's](https://github.com/slot-cfw/slot).

> [!WARNING]
> **Experimental, and built with AI assistance.** This fork adds a music and audiobook player
> to slot. I have experience in the field and did my best to follow the right patterns, but I am
> not an expert on this, and in the end I wanted a fast, clean music player running in slot.
> It may be unstable: expect rough edges, things that break or change between builds, and keep
> a backup of your card.
>
> Don't expect much support. I'm happy to help where I can, and happier still if someone forks
> it and carries on the work (I'd gladly use the mature fork!) :)

What I focused on:

- **Pocket use.** With the screen off, the shoulders skip or seek and the triggers play, pause
  or mark a place in a book, all found by feel; holding two shoulders locks the keys, or the
  screen going off can lock them, so nothing changes in a pocket. I haven't seen this in a
  handheld player before.
- **Performance.** It's a battery device: nothing runs while idle, and the screen is drawn only
  when something on it changes.
- **A decoupled design.** The player is its own crates, [mute](https://github.com/Majirefy/mute-player),
  with slot only hosting it, so it isn't tied to slot.
- **Minimal and modern.** Familiar keys, one kind of row, quiet animations, light and dark.
- **Pixel type.** Every label in slot and mute uses
  [Zpix (最像素)](https://github.com/SolidZORO/zpix-pixel-font) by SolidZORO, one pixel typeface
  for both Latin and CJK. [mute's fork](https://github.com/Majirefy/mute-player) carries the same
  face, so the player looks of a piece with the host.

## Music and audiobooks

QUICK MENU › MUSIC plays what is on the card, offline.

- **Music:** by artist, album, song, genre, year or folder, with album art, `.m3u` playlists,
  Favorites, Recently Played and Recently Added. Gapless, with Crossfade between albums, Volume
  Leveling, an equalizer (its presets and your own), synced lyrics and an optional visualizer.
- **Audiobooks:** each keeps its place, speed, chapters and bookmarks, with a sleep timer that
  stops at the end of a chapter, and In Progress and Finished lists.
- **In a pocket:** with the screen off (the lid closed, or POWER), L1 and R1 skip (in a book,
  jump back or on) and held seek; L2 and R2 play or pause, and held in a book mark the moment.
  Any two of them held lock the keys or unlock them. Settings › Screen Off chooses whether music
  pauses, keeps playing, or keeps playing with the keys locked.
- **On the card:** songs in `Music/`, books in `Audiobooks/` (or wherever `Config/music.txt`
  says), and the settings in `Config/music.txt`, with an example beside it. mute's
  [card guide](https://github.com/Majirefy/mute-player/blob/main/music/README.md) has the rest.
- **Formats:** MP3, AAC and Apple Lossless, FLAC, Ogg Vorbis, Opus and WAV.

<p align="center">
<img src=".github/resources/screenshots/music-01-music.png" width="48%" alt="The Music menu: Now Playing with the song beside it, Queue, Library, Playlists, Audiobooks and Settings">
<img src=".github/resources/screenshots/music-05-albums.png" width="48%" alt="Albums, each with its cover, under Play All">
</p>

<p align="center">
<img src=".github/resources/screenshots/music-12-now-playing.png" width="48%" alt="Now Playing: the album cover, the song, its artist and album, and Up Next">
<img src=".github/resources/screenshots/music-19-lyrics.png" width="48%" alt="Synced lyrics, the line being sung lit, the song's bar and time below">
</p>

<p align="center">
<img src=".github/resources/screenshots/music-38-visualizer.png" width="48%" alt="Now Playing with the visualizer on: a faint level meter beside the picture, moving with the music">
<img src=".github/resources/screenshots/music-26-book.png" width="48%" alt="An audiobook playing: the chapter, the next one, and the time the book has left">
</p>

## Features from pvaibhav's fork

Each feature links to a [wiki](https://github.com/pvaibhav/slot/wiki) page with screenshots, how it works, and what we measured.

- **[Lower input lag with automatic 120 Hz](https://github.com/pvaibhav/slot/wiki/120-Hz-and-run-ahead)** on supported RG SP, RG34XX SP, and RG34XX
  panels. Other panel revisions keep their existing refresh rate.
- **[Automatic CPU scaling](https://github.com/pvaibhav/slot/wiki/CPU-speed-and-battery)** with `schedutil` for GB, GBC, arqGBA, gpSP, and paused play.
  Running GBA games on mGBA use `performance` to keep frames on time.
- **arqGBA is the default GBA core**, running full speed under `schedutil` with cheats and GBA link cable support.
  Press Start on any cart to switch cores; battery saves work across all cores.
- **[Authentic LCD shaders](https://github.com/pvaibhav/slot/wiki/Authentic-shader)** recreate the reflective screens' colours, pixel grid, ghosting,
  and glass, with shadows from the dots and bezel. Game Boy offers Game Boy, Pocket, and
  Light models. The default bezel is cut from Harlequin's dmg-3x art, with its glass and
  power light. Pick **Authentic** under **Settings > Screen > your system > Shader**.
  **Reflection** in the same menu turns the glass's reflection off and keeps its shade.
  The shaders are also [available for NextUI](https://github.com/pvaibhav/authentic-shaders).
- ~~**LCD ghosting / interframe blending.**~~ Included upstream since **v1.10.0**
  as **Frame Blending** under Settings > Screen.
- ~~**[Frame Blending on the GPU.](https://github.com/pvaibhav/slot/wiki/GPU-frame-blending)**~~ Included upstream since **v1.16.0**.
  Mix and Ghosting work across cores, including gpSP and Gambatte. Authentic keeps its model-specific LCD response.
- **[Colour calibration](https://github.com/pvaibhav/slot/wiki/Panel-colour-calibration)** for the RG SP and RG34XXSP panels, based on an accurate 3x1D LUT
  measured by me. Both white point and gamma curve are corrected. Currently no other firmware
  has this!
- ~~Holding POWER **shuts down** directly, without showing a menu.~~
  Included upstream since **v1.8.0**. Restart is available from Settings > System > About with X.
- ~~**Home Wi-Fi.**~~ Included upstream since **v1.13.0** as the **Network** menu. Join your
  network from **System > Wi-Fi**. slot deletes the old `Config/wifi.toml` on first start.
- **[Wi-Fi stays connected while you play.](https://github.com/pvaibhav/slot/wiki/RetroAchievements#wi-fi-during-a-game)** If Wi-Fi is connected when you put a cart in, it
  stays connected, so RetroAchievements stay online. slot never starts a connection during a
  game, because a scan can stall frames.
- ~~**Online cart label scraping.**~~ Included upstream since **v1.13.0** as **Fetch Missing
  Art** under Network. No Wi-Fi? Put `Artwork.pack` from the release page in your card's
  `Labels` folder and slot labels your carts from that instead. It holds 5,472 labels for
  GB, GBC and GBA in one download. See [Cart labels](https://github.com/pvaibhav/slot/wiki/Cart-labels).
- **[RetroAchievements.](https://github.com/pvaibhav/slot/wiki/RetroAchievements)** You can earn softcore GB, GBC, and GBA achievements, online or offline.
  Put your account in `Config/retroachievements.toml` for this to work. slot caches all your
  games' achievements while Wi-Fi is connected. Once that sync is done, you can play away from
  Wi-Fi and keep what you earn. It syncs when Wi-Fi connects again. When you play
  with Wi-Fi connected, your achievements sync in real time with rich presence.
  A holographic trophy seal on a cart's label shows it's ready to earn achievements offline.
- ~~**Linking over home Wi-Fi.**~~ Removed. Links use upstream's direct link, which needs no
  network. Wi-Fi is off during a link, and achievements you earn then sync after it ends.
- **[Cheats.](https://github.com/pvaibhav/slot/wiki/Cheats)** Put `Cheats.pack` from the release page in `Cheats/`, and a game's cheats from the
  libretro database appear under **Cheats** in its in-game menu, each with an On/Off switch.
  slot remembers which are on for each game. To use your own, add a RetroArch `.cht` file named
  after the ROM to `Cheats/GBA`, `Cheats/GB` or `Cheats/GBC`. Cheats need the mGBA or arqGBA core.
  Gambatte, the default Game Boy core on new cards since v1.14.0, has no cheats yet.
- ~~**Network time from BaseOS and `slot.local` beside the device's own name.**~~ Included
  upstream since **v1.15.0**. **Set Automatically** uses BaseOS's network time, and Gamebit
  answers at `slot.local` alongside `<hostname>.local`, with a numbered name on conflicts.
- **[Updates from this fork.](https://github.com/pvaibhav/slot/wiki/Updates-and-releases)** System > Check for Updates installs this fork's releases, never
  upstream's.

Your Frame Blending choice carries over when you update.

With Authentic, GB and GBC games run smoothly at a lower CPU speed, which saves battery.
GBA games on mGBA run at full speed so they stay smooth.

## How to configure

Join your Wi-Fi network from **Settings > System > Wi-Fi** in the shelf menu. For RetroAchievements, the release
includes `Config/retroachievements.toml.example`. Remove `.example` from the name, and fill in
your account. Everything else is automatic.

## Getting it

Download the zip from [this fork's releases](https://github.com/Majirefy/slot/releases)
and put it on the card as upstream's guide says for slot. Its
[release notes](RELEASE_NOTES.md) describe the changes since the previous fork release.

A release uses upstream's version with a `-majirefy` suffix: `v1.16.0-majirefy.1` was the
first built on upstream 1.16.0, and this release is `v1.16.0-majirefy.9`.

## Core updates

After a successful release, and once a week, the `update cores` action resolves the newest
upstream revision of every emulator core, builds the aarch64 cores and runs the available
compatibility checks. It opens a draft pull request and marks it ready only when those checks
pass. Cores that publish a stable GitHub release follow it; a core without releases follows its
default branch. arqGBA's Arqulators submodule moves with the selected arqGBA revision.

The action opens its pull request with the repository's token. In the repository's Settings ›
Actions › General, workflow permissions must allow GitHub Actions to create and approve pull
requests.

## HDMI output

On an H700 handheld, connecting an HDMI cable moves the picture and sound to the TV; disconnecting
returns both to the handheld. This has been checked on an RG SP, including plugging and unplugging
while slot is running. On a 720p TV, picture is drawn at 864x486, then shown at a four-thirds
scale in a 1152x648 viewport centred in 1280x720, with black margins around it. That keeps the
cost of its games and effects within what the handheld can draw while keeping up with sound, and
gives every three picture pixels four TV pixels, so the grid and dot shaders stay even in the
integer-scaled layouts the handheld uses by default.

## Credits

slot is Brandon Kowalski's, with art by [Markus](https://github.com/MarkusMaribu); mGBA, gpSP,
Gambatte and arqGBA play the games; pvaibhav's fork adds its own features on top. As upstream
says, its frontend was put together with Claude, and this fork's player was written with AI
assistance too. The interface uses [Zpix (最像素)](https://github.com/SolidZORO/zpix-pixel-font)
by SolidZORO; its terms are beside the font and in `System/licenses/`.
Licences, and every crate the player links, are in `System/licenses/` on the card.
