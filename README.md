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

## Getting it

Download the zip from [this fork's releases](https://github.com/Majirefy/slot/releases)
and put it on the card as upstream's guide says for slot. Its
[release notes](RELEASE_NOTES.md) describe the changes since the previous fork release.

A release uses upstream's version with a `-majirefy` suffix: `v1.16.0-majirefy.1` was the
first built on upstream 1.16.0, and this release is `v1.16.0-majirefy.7`.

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
