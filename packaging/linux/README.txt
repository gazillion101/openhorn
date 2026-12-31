OpenHorn for Linux (x64)

Unpack and run:

    tar -xzf OpenHorn-linux-x64.tar.gz
    ./OpenHorn-linux-x64/OpenHorn

It is one program. Nothing is installed; delete the folder to remove it.


What it needs

- A 64-bit Intel or AMD processor from about 2009 on.
- A system with glibc 2.35 or newer: Ubuntu 22.04 and later, Debian 12 and later, Fedora, Arch and its
  relatives (CachyOS, Manjaro, EndeavourOS), openSUSE Tumbleweed and Leap 15.6, Linux Mint 21 and later.
- ALSA's library (alsa-lib, libasound2). It is on practically every desktop system.
- A graphical session (X11 or Wayland) with working OpenGL.


What it will not run on

- Older systems: Ubuntu 20.04, Debian 11, RHEL / Rocky / AlmaLinux 8 (and probably 9), openSUSE Leap 15.5
  and earlier. The program would say a GLIBC version was not found.
- Systems without glibc: Alpine, Void (musl).
- NixOS and Guix, without the usual tools for running programs built elsewhere.
- ARM machines (Raspberry Pi, ARM laptops) and 32-bit systems.

On any of these, build it from source: see the README in the repository
(https://github.com/gazillion101/openhorn), in short `cd rt && cargo build --release --features single --bin gui`.


Sound and MIDI

- Sound goes through ALSA. On a current desktop that means through PipeWire or PulseAudio, and it just works.
  The app is not a JACK client; with JACK alone running and holding the sound card, it may get no sound.
- A wind controller or keyboard is found as an ALSA MIDI port.
- For low latency the app asks for real-time priority and carries on without it if the system says no. If the
  sound crackles, that is the first thing to look at (membership of the "audio" group, or rtkit).


How far it has been tested

This build has been run on Ubuntu 24.04 only. On other distributions it should work for the reasons above,
but nobody has tried it yet. If it does not start on yours, please open an issue and include what the
terminal prints: https://github.com/gazillion101/openhorn/issues

There is no signature on Linux. The file's SHA-256 checksum is given on the release page.
