#!/usr/bin/env python3
"""Generates the Mafia Empire promo score and sound design.

No paid assets: the music is rendered from a MIDI composition through the
GeneralUser GS SoundFont (free for any use, by S. Christian Collins) with
`tinysoundfont`, and the sound design (risers, sub booms, whooshes, shimmer)
is synthesised with numpy. Output: a 48 kHz stereo WAV, 96.0 s.

Usage: python3 score.py <soundfont.sf2> <out.wav>
"""
import sys
import wave
import numpy as np

import tinysoundfont

SR = 48000
DURATION = 96.0
N = int(SR * DURATION)

# Scene boundaries from film.html (seconds).
B = [0.0, 6.6, 14.2, 21.2, 30.2, 38.8, 46.8, 55.2, 62.8, 70.8, 80.2, 89.2, 96.0]

# ---------------------------------------------------------------------------
# MIDI note helpers
# ---------------------------------------------------------------------------
NOTE = {"C": 0, "C#": 1, "Db": 1, "D": 2, "D#": 3, "Eb": 3, "E": 4, "F": 5, "F#": 6, "Gb": 6,
        "G": 7, "G#": 8, "Ab": 8, "A": 9, "A#": 10, "Bb": 10, "B": 11}


def n(name):
    """'D3' -> 50, 'Bb2' -> 46."""
    if isinstance(name, int):
        return name
    pitch = name[:-1]
    octave = int(name[-1])
    return 12 * (octave + 1) + NOTE[pitch]


class Track:
    """Collects note events on one MIDI channel and renders them at a time."""

    def __init__(self, events, channel, program, volume=100, pan=64, bank=0):
        self.events = events
        self.ch = channel
        self.program = program
        self.volume = volume
        self.pan = pan
        self.bank = bank

    def note(self, t, dur, pitch, vel=90):
        self.events.append((round(t, 4), 0, self.ch, n(pitch), int(vel)))
        self.events.append((round(t + dur, 4), 1, self.ch, n(pitch), 0))


def build_cues():
    ev = []
    drums = Track(ev, 9, 0, volume=100)
    pad = Track(ev, 0, 48, volume=92, pan=58)        # String Ensemble 1
    cello = Track(ev, 1, 42, volume=104, pan=74)     # Cello
    horn = Track(ev, 2, 60, volume=100, pan=50)      # French Horn
    piano = Track(ev, 3, 0, volume=100, pan=60)      # Grand Piano
    choir = Track(ev, 4, 52, volume=88, pan=64)      # Choir Aahs
    timp = Track(ev, 5, 47, volume=104, pan=64)      # Timpani
    trem = Track(ev, 6, 44, volume=96, pan=60)       # Tremolo Strings
    harp = Track(ev, 7, 46, volume=96, pan=70)       # Orchestral Harp
    brass = Track(ev, 8, 61, volume=96, pan=56)      # Brass Section
    shaker = Track(ev, 11, 82, volume=72, pan=64)    # Shaker
    tromb = Track(ev, 12, 57, volume=98, pan=60)     # Trombone
    trumpet = Track(ev, 13, 56, volume=92, pan=66)   # Trumpet
    bass = Track(ev, 14, 43, volume=104, pan=64)     # Contrabass
    strings2 = Track(ev, 15, 49, volume=88, pan=68)  # Slow Strings

    beat = 60.0 / 90.0  # 0.6667 s
    bar = beat * 4

    def chord_pad(t, dur, notes, vel=70, tr=pad):
        for p in notes:
            tr.note(t, dur, p, vel)

    def piano_chord(t, dur, notes, vel=72, spread=0.018):
        for i, p in enumerate(notes):
            piano.note(t + i * spread, dur, p, vel)

    def ostinato(t0, t1, root, pattern, step=beat / 2, vel=88, tr=cello, octave=0):
        """pattern: list of semitone offsets (None = rest) repeated until t1."""
        i = 0
        t = t0
        while t < t1 - 1e-6:
            off = pattern[i % len(pattern)]
            if off is not None:
                tr.note(t, step * 0.92, n(root) + off + 12 * octave, vel + (6 if i % 4 == 0 else 0))
            t += step
            i += 1

    def bassline(t0, t1, root, step=beat):
        t = t0
        while t < t1 - 1e-6:
            bass.note(t, step * 0.95, root, 100)
            t += step

    def drums_kick(t0, t1, pattern, step=beat / 2, vel=96):
        t = t0
        i = 0
        while t < t1 - 1e-6:
            v = pattern[i % len(pattern)]
            if v:
                drums.note(t, 0.12, 36, vel * v)
            t += step
            i += 1

    def timp_hit(t, pitch, vel=112, dur=1.2):
        timp.note(t, dur, pitch, vel)

    def roll(t0, t1, pitch, vel0=50, vel1=120, rate=0.0667):
        t = t0
        while t < t1:
            p = (t - t0) / max(1e-6, t1 - t0)
            timp.note(t, rate * 0.9, pitch, vel0 + (vel1 - vel0) * p)
            t += rate

    # -----------------------------------------------------------------------
    # 1. TITLE (0 - 6.6)
    # -----------------------------------------------------------------------
    # Low drone: D1/D2 strings, horn swell, timpani accents, choir enters, theme hint.
    chord_pad(0.0, 6.9, ["D2", "A2", "D3", "F3"], 62, tr=strings2)
    chord_pad(0.0, 6.9, ["D3", "A3"], 58, tr=pad)
    bass.note(0.0, 3.4, "D1", 104)
    bass.note(3.3, 3.3, "Bb0", 100)
    choir.note(1.1, 3.0, "D4", 62)
    choir.note(1.1, 3.0, "F4", 58)
    choir.note(3.4, 3.2, "Bb3", 68)
    choir.note(3.4, 3.2, "D4", 64)
    horn.note(0.35, 1.5, "D3", 92)
    horn.note(1.9, 1.3, "A3", 84)
    horn.note(3.3, 1.6, "Bb2", 92)
    horn.note(4.9, 1.7, "A2", 98)
    timp_hit(0.0, "D2", 118, 2.0)
    timp_hit(1.25, "D2", 84, 1.4)
    timp_hit(2.5, "D2", 98, 1.6)
    timp_hit(3.35, "Bb1", 104, 1.6)
    timp_hit(5.0, "A1", 108, 1.6)
    roll(5.6, 6.6, "A1", 46, 118, 0.0625)
    # The "mafia" theme motif (D - F - A - G - F - E - D), played by horn + cello.
    motif = [(1.3, 0.55, "D3"), (1.85, 0.3, "F3"), (2.15, 0.55, "A3"), (2.7, 0.3, "G3"),
             (3.0, 0.34, "F3"), (3.34, 0.3, "E3"), (3.64, 0.5, "D3"), (4.3, 0.35, "F3"),
             (4.65, 0.3, "G3"), (4.95, 0.5, "A3"), (5.45, 0.35, "C4"), (5.8, 0.7, "D4")]
    for t, d, p in motif:
        horn.note(t, d, p, 92 if t > 3 else 78)
        cello.note(t, d, n(p) - 12, 84)

    # -----------------------------------------------------------------------
    # 2. CREATE (6.6 - 14.2) - piano + harp, light heartbeat pulse
    # -----------------------------------------------------------------------
    t0, t1 = B[1], B[2]
    chord_pad(t0, t1 - t0, ["Bb2", "F3", "Bb3", "D4"], 54, tr=strings2)
    chord_pad(t0 + bar, t1 - t0 - bar, ["G2", "D3", "G3", "Bb3"], 54, tr=strings2)
    chord_pad(t0 + 2 * bar, t1 - t0 - 2 * bar, ["A2", "E3", "A3", "C#4"], 56, tr=strings2)
    piano_chord(t0 + 0.05, 1.6, ["Bb2", "F3", "D4", "F4"], 66)
    piano_chord(t0 + bar + 0.05, 1.6, ["G2", "D3", "Bb3", "D4"], 66)
    piano_chord(t0 + 2 * bar + 0.05, 1.6, ["A2", "E3", "C#4", "E4"], 68)
    harp_notes = [
        (t0 + 0.5, "F4"), (t0 + 0.8, "D5"), (t0 + 1.1, "Bb4"), (t0 + 1.4, "F4"), (t0 + 1.7, "D5"), (t0 + 2.0, "A4"),
        (t0 + bar + 0.5, "D5"), (t0 + bar + 0.8, "Bb4"), (t0 + bar + 1.1, "G4"), (t0 + bar + 1.4, "D5"), (t0 + bar + 1.7, "Bb4"), (t0 + bar + 2.0, "G4"),
        (t0 + 2 * bar + 0.4, "E5"), (t0 + 2 * bar + 0.7, "C#5"), (t0 + 2 * bar + 1.0, "A4"), (t0 + 2 * bar + 1.3, "E5"),
    ]
    for t, p in harp_notes:
        harp.note(t, 1.1, p, 76)
    for i in range(int((t1 - t0) / (beat / 2))):
        t = t0 + i * beat / 2
        if i % 4 == 0:
            drums.note(t, 0.1, 36, 64)
        shaker.note(t, 0.08, 70, 52 if i % 2 else 64)
    cello.note(t0, 2.2, "Bb2", 70)
    cello.note(t0 + bar, 2.2, "G2", 70)
    cello.note(t0 + 2 * bar, t1 - t0 - 2 * bar, "A2", 74)

    # -----------------------------------------------------------------------
    # 3. DASHBOARD / NEXT MOVES (14.2 - 30.2) - groove: ostinato, bass, kick
    # -----------------------------------------------------------------------
    t0, t1 = B[2], B[4]
    prog = [("D2", ["D3", "F3", "A3", "D4"]), ("D2", ["D3", "F3", "A3", "D4"]),
            ("Bb1", ["Bb2", "D3", "F3", "Bb3"]), ("A1", ["A2", "C#3", "E3", "A3"])]
    ost = [0, 0, 3, 0, 7, 0, 3, 0]
    t = t0
    k = 0
    while t < t1 - 1e-6:
        root, ch = prog[k % 4]
        seg_end = min(t + bar, t1)
        ostinato(t, seg_end, root, ost, beat / 2, 86, octave=1)
        bassline(t, seg_end, root, beat)
        piano_chord(t + 0.02, 1.3, ch, 70)
        chord_pad(t, seg_end - t, ch, 58)
        drums_kick(t, seg_end, [1, 0, 0.7, 0, 1, 0, 0.8, 0.5], beat / 2, 92)
        # sidestick on 2 and 4, shaker 16ths
        for off_b in (1, 3):
            tt = t + off_b * beat
            if tt < seg_end:
                drums.note(tt, 0.08, 37, 84)
        for j in range(int((seg_end - t) / (beat / 4))):
            shaker.note(t + j * beat / 4, 0.06, 70, 50 if j % 2 else 62)
        t += bar
        k += 1
    # Melodic line on strings for the second half (21.2 - 30.2)
    mel = [(0, 1, "A4"), (1, 0.5, "G4"), (1.5, 0.5, "F4"), (2, 1, "D4"), (3, 0.5, "F4"), (3.5, 0.5, "G4"),
           (4, 1.5, "A4"), (5.5, 0.5, "C5"), (6, 1, "D5"), (7, 0.5, "C5"), (7.5, 0.5, "A4"),
           (8, 1, "Bb4"), (9, 0.5, "A4"), (9.5, 0.5, "G4"), (10, 1, "F4"), (11, 0.5, "D4"), (11.5, 0.5, "F4"),
           (12, 1.5, "E4"), (13.5, 0.5, "G4"), (14, 1, "A4")]
    for b, d, p in mel:
        strings2.note(t0 + 8 * beat + b * beat, d * beat * 0.96, p, 78)
        trumpet.note(t0 + 8 * beat + b * beat, d * beat * 0.9, n(p) - 0, 58)

    # -----------------------------------------------------------------------
    # 4. CRIMES / BUSINESSES (30.2 - 46.8) - fuller: brass stabs, toms, melody
    # -----------------------------------------------------------------------
    t0, t1 = B[4], B[6]
    t = t0
    k = 0
    while t < t1 - 1e-6:
        # chords: Dm Dm Bb C | Dm F Gm A
        seq = [("D2", ["D3", "F3", "A3", "D4"]), ("D2", ["D3", "F3", "A3", "D4"]),
               ("Bb1", ["Bb2", "D3", "F3", "Bb3"]), ("C2", ["C3", "E3", "G3", "C4"]),
               ("D2", ["D3", "F3", "A3", "D4"]), ("F2", ["F3", "A3", "C4", "F4"]),
               ("G2", ["G3", "Bb3", "D4", "G4"]), ("A1", ["A2", "C#3", "E3", "A3"])]
        root, ch = seq[k % 8]
        seg_end = min(t + bar, t1)
        ostinato(t, seg_end, root, [0, 7, 12, 7, 0, 7, 12, 7], beat / 2, 92, octave=1)
        bassline(t, seg_end, root, beat)
        piano_chord(t + 0.02, 1.2, ch, 74)
        chord_pad(t, seg_end - t, ch, 62)
        brass.note(t, 0.28, n(ch[0]) - 0, 92)
        brass.note(t, 0.28, n(ch[2]), 88)
        brass.note(t + 1.5 * beat, 0.24, n(ch[1]), 86)
        drums_kick(t, seg_end, [1, 0, 0.8, 0, 1, 0, 0.8, 0.7], beat / 2, 100)
        for off_b, tom in ((1, 38), (3, 38)):
            tt = t + off_b * beat
            if tt < seg_end:
                drums.note(tt, 0.14, 38, 92)
        for j, off in enumerate([0, 0.5, 0.75, 1.5, 2, 2.5, 2.75, 3.5]):
            tt = t + off * beat
            if tt < seg_end:
                drums.note(tt, 0.2, 45 if j % 2 else 47, 78 + (10 if j in (2, 6) else 0))
        for j in range(int((seg_end - t) / (beat / 4))):
            shaker.note(t + j * beat / 4, 0.06, 70, 54 if j % 2 else 66)
        t += bar
        k += 1
    # Lead melody (violins + trumpet an octave lower dynamics) over 30.2 - 46.8.
    lead = [
        (0, 1, "D5"), (1, 0.5, "E5"), (1.5, 0.5, "F5"), (2, 1.5, "A5"), (3.5, 0.5, "G5"), (4, 1, "F5"), (5, 0.5, "E5"), (5.5, 0.5, "D5"), (6, 1, "F5"), (7, 1, "A5"),
        (8, 1, "Bb5"), (9, 0.5, "A5"), (9.5, 0.5, "G5"), (10, 1.5, "F5"), (11.5, 0.5, "E5"), (12, 1, "G5"), (13, 0.5, "F5"), (13.5, 0.5, "E5"), (14, 1, "C5"), (15, 1, "E5"),
        (16, 1, "D5"), (17, 0.5, "F5"), (17.5, 0.5, "A5"), (18, 1.5, "D6"), (19.5, 0.5, "C6"), (20, 1, "A5"), (21, 0.5, "G5"), (21.5, 0.5, "F5"), (22, 1, "A5"), (23, 1, "C6"),
        (24, 1, "Bb5"), (25, 0.5, "A5"), (25.5, 0.5, "G5"), (26, 1, "D5"), (27, 0.5, "G5"), (27.5, 0.5, "A5"), (28, 1.5, "A5"), (29.5, 0.5, "C#6"), (30, 1, "E6"), (31, 1, "C#6"),
    ]
    for b, d, p in lead:
        tt = t0 + b * beat
        if tt < t1 - 0.05:
            strings2.note(tt, d * beat * 0.95, p, 84)
            trumpet.note(tt, min(d * beat * 0.9, 0.9), n(p) - 12, 66)

    # -----------------------------------------------------------------------
    # 5. CITY MAP / WAR (46.8 - 62.8) - war drums, low brass, choir; hit at 55.2
    # -----------------------------------------------------------------------
    t0, t1 = B[6], B[8]
    t = t0
    k = 0
    seq = [("D2", ["D3", "F3", "A3", "D4"]), ("D2", ["D3", "F3", "A3", "D4"]),
           ("Bb1", ["Bb2", "D3", "F3", "Bb3"]), ("A1", ["A2", "C#3", "E3", "A3"])]
    while t < t1 - 1e-6:
        root, ch = seq[k % 4]
        seg_end = min(t + bar, t1)
        # driving 16th low ostinato
        ostinato(t, seg_end, root, [0, 0, 0, 7, 0, 0, 12, 7], beat / 4, 96, tr=cello, octave=1)
        bassline(t, seg_end, root, beat)
        chord_pad(t, seg_end - t, ch, 66)
        for p in ch:
            choir.note(t, seg_end - t, n(p) + 12, 70)
        tromb.note(t, seg_end - t, root, 92)
        tromb.note(t, seg_end - t, n(ch[1]), 84)
        # war drums
        drums_kick(t, seg_end, [1, 0, 0.6, 0.6, 1, 0, 0.7, 0.7], beat / 4, 104)
        for off, pitch, vel in ((0.0, 41, 108), (0.75, 41, 92), (1.5, 45, 100), (2.0, 47, 110), (2.75, 45, 92), (3.25, 43, 96), (3.5, 41, 100), (3.75, 41, 106)):
            tt = t + off * beat
            if tt < seg_end:
                drums.note(tt, 0.22, pitch, vel)
        for off in (0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5):
            tt = t + off * beat
            if tt < seg_end:
                drumhit = 36 if off in (0.0, 2.0) else 38
                drums.note(tt, 0.1, drumhit, 88)
        t += bar
        k += 1
    timp_hit(t0, "D2", 112, 1.6)
    # War horn theme (D - A - Bb - A - G - A - D) 46.8 - 62.8
    war_theme = [
        (0, 1.5, "D4"), (1.5, 0.5, "D4"), (2, 2, "A3"), (4, 1, "Bb3"), (5, 1, "A3"), (6, 2, "F3"),
        (8, 1.5, "D4"), (9.5, 0.5, "F4"), (10, 2, "G4"), (12, 1, "F4"), (13, 1, "E4"), (14, 2, "A3"),
        (16, 1.5, "D4"), (17.5, 0.5, "D4"), (18, 1, "A3"), (19, 1, "Bb3"), (20, 2, "D4"), (22, 2, "C4"),
    ]
    for b, d, p in war_theme:
        tt = t0 + b * beat
        if tt < t1 - 0.05:
            duration = min(d * beat * 0.94, t1 - tt - 0.02)
            horn.note(tt, duration, p, 104)
            nbp = n(p) - 12
            # horn is recorded an octave high in some banks; add low brass for weight
            tromb.note(tt, duration, nbp, 86)
    # Accent at 55.2 (war scene) and 59.2 (district taken)
    timp_hit(B[7], "D2", 120, 2.0)
    roll(B[7] - 0.9, B[7], "A1", 50, 120, 0.06)
    for p in ["D3", "A3", "D4", "F4"]:
        brass.note(B[7], 0.9, p, 106)
    timp_hit(59.2, "A1", 112, 1.8)
    for p in ["A2", "E3", "A3", "C#4"]:
        brass.note(59.2, 0.8, p, 104)
    roll(62.0, 62.8, "A1", 52, 112, 0.0625)

    # -----------------------------------------------------------------------
    # 6. POLICE (62.8 - 70.8) - tension: tremolo, pulse, sparse hits
    # -----------------------------------------------------------------------
    t0, t1 = B[8], B[9]
    chord_pad(t0, t1 - t0, ["D2", "A2"], 70, tr=trem)
    chord_pad(t0, 4.0, ["D3", "F3", "A3"], 64, tr=trem)
    chord_pad(t0 + 4.0, t1 - t0 - 4.0, ["C#3", "E3", "A3"], 72, tr=trem)
    bass.note(t0, 4.0, "D1", 102)
    bass.note(t0 + 4.0, t1 - t0 - 4.0, "A0", 104)
    for i in range(int((t1 - t0) / (beat / 2))):
        tt = t0 + i * beat / 2
        drums.note(tt, 0.08, 37, 72 + (12 if i % 4 == 0 else 0))
        if i % 4 == 0:
            drums.note(tt, 0.16, 41, 104)
        if i % 8 == 6:
            drums.note(tt, 0.2, 47, 104)
        shaker.note(tt, 0.05, 70, 46)
    timp_hit(t0, "D2", 108, 1.6)
    timp_hit(t0 + 4.0, "A1", 112, 1.6)
    # siren-like rising muted trumpet line
    for b, d, p in [(2, 1, "A3"), (3, 1, "Bb3"), (4, 1, "C#4"), (5, 1, "D4"), (6, 0.5, "E4"), (6.5, 0.5, "F4"), (7, 1, "E4")]:
        tt = t0 + b * beat
        if tt < t1 - 0.05:
            trumpet.note(tt, min(d * beat * 0.9, t1 - tt - 0.03), p, 64)
    roll(t1 - 1.6, t1, "A1", 48, 118, 0.058)

    # -----------------------------------------------------------------------
    # 7. CREW / DIALOGS (70.8 - 80.2) - warm groove returns
    # -----------------------------------------------------------------------
    t0, t1 = B[9], B[10]
    t = t0
    k = 0
    seq = [("D2", ["D3", "F3", "A3", "D4"]), ("Bb1", ["Bb2", "D3", "F3", "Bb3"]),
           ("F2", ["F3", "A3", "C4", "F4"]), ("C2", ["C3", "E3", "G3", "C4"])]
    while t < t1 - 1e-6:
        root, ch = seq[k % 4]
        seg_end = min(t + bar, t1)
        ostinato(t, seg_end, root, [0, 7, 12, 7, 0, 7, 12, 7], beat / 2, 86, octave=1)
        bassline(t, seg_end, root, beat)
        piano_chord(t + 0.02, 1.3, ch, 76)
        chord_pad(t, seg_end - t, ch, 58)
        drums_kick(t, seg_end, [1, 0, 0.7, 0, 1, 0, 0.7, 0.5], beat / 2, 90)
        for off_b in (1, 3):
            tt = t + off_b * beat
            if tt < seg_end:
                drums.note(tt, 0.08, 37, 80)
        for j in range(int((seg_end - t) / (beat / 4))):
            shaker.note(t + j * beat / 4, 0.06, 70, 46 if j % 2 else 58)
        t += bar
        k += 1
    # Harp arpeggios and a piano melody answering the theme
    for i in range(int((t1 - t0) / (beat / 2))):
        tt = t0 + i * beat / 2
        root, ch = seq[(i // 8) % 4]
        harp.note(tt, 0.9, n(ch[i % 4]) + 12, 70)
    for b, d, p in [(0, 1, "A4"), (1, 0.5, "F4"), (1.5, 0.5, "A4"), (2, 0.5, "Bb4"), (2.5, 0.5, "A4"), (3, 1, "F4"),
                    (4, 1, "D5"), (5, 0.5, "C5"), (5.5, 0.5, "Bb4"), (6, 1.5, "A4"), (8, 1, "C5"), (9, 0.5, "A4"), (9.5, 0.5, "C5"), (10, 0.5, "D5"), (10.5, 0.5, "C5"), (11, 1, "A4"),
                    (12, 1, "G4"), (13, 0.5, "A4"), (13.5, 0.5, "C5")]:
        tt = t0 + b * beat
        if tt < t1 - 0.1:
            piano.note(tt, d * beat * 1.1, p, 84)
    roll(t1 - 1.4, t1, "A1", 50, 120, 0.056)

    # -----------------------------------------------------------------------
    # 8. BOSS OF THE CITY (80.2 - 89.2) - full hero statement
    # -----------------------------------------------------------------------
    t0, t1 = B[10], B[11]
    t = t0
    k = 0
    seq = [("D2", ["D3", "F3", "A3", "D4"]), ("Bb1", ["Bb2", "D3", "F3", "Bb3"]),
           ("F2", ["F3", "A3", "C4", "F4"]), ("C2", ["C3", "E3", "G3", "C4"]),
           ("D2", ["D3", "F3", "A3", "D4"]), ("Bb1", ["Bb2", "D3", "F3", "Bb3"]), ("G2", ["G3", "Bb3", "D4", "G4"])]
    while t < t1 - 1e-6:
        root, ch = seq[k % len(seq)]
        seg_end = min(t + bar, t1)
        ostinato(t, seg_end, root, [0, 7, 12, 7, 0, 7, 12, 7], beat / 2, 96, octave=1)
        bassline(t, seg_end, root, beat)
        piano_chord(t + 0.02, 1.2, ch, 80)
        chord_pad(t, seg_end - t, ch, 70)
        for p in ch:
            choir.note(t, seg_end - t, n(p) + 12, 78)
        tromb.note(t, seg_end - t, root, 94)
        tromb.note(t, seg_end - t, n(ch[1]), 88)
        brass.note(t, 0.3, n(ch[0]), 96)
        brass.note(t, 0.3, n(ch[2]), 94)
        drums_kick(t, seg_end, [1, 0, 0.7, 0, 1, 0, 0.8, 0.7], beat / 2, 102)
        for off_b in (1, 3):
            tt = t + off_b * beat
            if tt < seg_end:
                drums.note(tt, 0.14, 38, 96)
        for off, pitch in ((0.0, 41), (1.5, 45), (2.0, 47), (2.5, 45), (3.0, 43), (3.5, 41)):
            tt = t + off * beat
            if tt < seg_end:
                drums.note(tt, 0.22, pitch, 100)
        for j in range(int((seg_end - t) / (beat / 4))):
            shaker.note(t + j * beat / 4, 0.06, 70, 58 if j % 2 else 70)
        t += bar
        k += 1
    timp_hit(t0, "D2", 124, 2.2)
    drums.note(t0, 0.3, 49, 112)
    # Hero theme: D A D' C' A Bb A G A ...
    hero = [
        (0, 1.5, "D4"), (1.5, 0.5, "D4"), (2, 1, "A4"), (3, 1, "F4"), (4, 1.5, "D5"), (5.5, 0.5, "C5"), (6, 1, "Bb4"), (7, 1, "A4"),
        (8, 1.5, "C5"), (9.5, 0.5, "C5"), (10, 1, "F5"), (11, 1, "A4"), (12, 1.5, "G4"), (13.5, 0.5, "A4"), (14, 1, "C5"), (15, 1, "E5"),
        (16, 1.5, "D5"), (17.5, 0.5, "D5"), (18, 1, "A4"), (19, 1, "D5"), (20, 2, "F5"), (22, 1, "D5"), (23, 1, "Bb4"),
        (24, 1.5, "G5"), (25.5, 0.5, "F5"), (26, 1, "D5"), (27, 1, "G5"), (28, 2, "D5"),
    ]
    for b, d, p in hero:
        tt = t0 + b * beat
        if tt < t1 - 0.05:
            duration = min(d * beat * 0.93, t1 - tt - 0.02)
            horn.note(tt, duration, n(p) - 12, 112)
            trumpet.note(tt, duration, p, 100)
            strings2.note(tt, duration, p, 90)
    timp_hit(84.8, "A1", 116, 1.8)
    drums.note(84.8, 0.3, 49, 98)
    roll(t1 - 1.5, t1, "A1", 52, 124, 0.055)

    # -----------------------------------------------------------------------
    # 9. END CARD (89.2 - 96.0) - final cadence, timpani roll, ring out
    # -----------------------------------------------------------------------
    t0 = B[11]
    # D major (Picardy) final chord with added 9th colour
    final_ch = ["D2", "A2", "D3", "F#3", "A3", "D4", "F#4", "A4"]
    for p in final_ch:
        pad.note(t0, 6.4, p, 86)
        strings2.note(t0, 6.4, p, 80)
    for p in ["F#4", "A4", "D5"]:
        choir.note(t0, 6.0, p, 84)
    bass.note(t0, 6.4, "D1", 110)
    tromb.note(t0, 5.6, "D2", 96)
    tromb.note(t0, 5.6, "A2", 92)
    horn.note(t0, 3.0, "D4", 104)
    horn.note(t0 + 1.6, 3.0, "A3", 94)
    timp_hit(t0, "D2", 126, 3.0)
    drums.note(t0, 0.4, 49, 116)
    roll(t0 + 0.1, t0 + 2.2, "D2", 84, 60, 0.075)
    timp_hit(t0 + 2.6, "D2", 92, 2.6)
    # Theme closing tag, horn + trumpet
    for b, d, p in [(1.0, 0.5, "A4"), (1.5, 0.5, "F#4"), (2.0, 0.5, "A4"), (2.5, 1.0, "D5"), (3.6, 1.8, "A4")]:
        tt = t0 + b * 0.66
        horn.note(tt, d * 0.66, n(p) - 12, 100)
        trumpet.note(tt, d * 0.66, p, 88)
    # Harp flourish
    for i, p in enumerate(["D3", "A3", "D4", "F#4", "A4", "D5", "F#5", "A5", "D6"]):
        harp.note(t0 + 0.12 + i * 0.085, 2.4, p, 86 - i * 3)
    return ev


def render_midi(events, sf2_path):
    synth = tinysoundfont.Synth(samplerate=SR, gain=-3.0)
    sfid = synth.sfload(sf2_path)
    for ch, prog, vol, pan in [(0, 48, 92, 58), (1, 42, 104, 74), (2, 60, 100, 50), (3, 0, 100, 60),
                               (4, 52, 88, 64), (5, 47, 104, 64), (6, 44, 96, 60), (7, 46, 96, 70),
                               (8, 61, 96, 56), (11, 82, 72, 64), (12, 57, 98, 60), (13, 56, 92, 66),
                               (14, 43, 104, 64), (15, 49, 88, 68)]:
        synth.program_select(ch, sfid, 0, prog)
        synth.control_change(ch, 7, vol)
        synth.control_change(ch, 10, pan)
        synth.control_change(ch, 91, 48)  # reverb send
    synth.control_change(9, 7, 100)
    synth.control_change(9, 10, 64)

    events = sorted(events, key=lambda e: (e[0], e[1]))
    out = np.zeros((N, 2), dtype=np.float32)
    pos = 0
    cursor = 0
    for ev in events:
        t_ev, kind, ch, key, vel = ev
        target = min(N, int(t_ev * SR))
        while pos < target:
            step = target - pos
            buf = np.frombuffer(synth.generate(step), dtype=np.float32).reshape(-1, 2).copy()
            out[pos:pos + step] = buf
            pos += step
        if kind == 0:
            synth.noteon(ch, key, vel)
        else:
            synth.noteoff(ch, key)
        cursor += 1
    while pos < N:
        step = min(4096, N - pos)
        buf = np.frombuffer(synth.generate(step), dtype=np.float32).reshape(-1, 2).copy()
        out[pos:pos + step] = buf
        pos += step
    return out.astype(np.float64)


# ---------------------------------------------------------------------------
# Sound design (numpy)
# ---------------------------------------------------------------------------
rng = np.random.default_rng(4127)


def fft_filter(x, lo=None, hi=None, slope=0.25):
    """Smooth band filter in the frequency domain (zero phase)."""
    spec = np.fft.rfft(x)
    freqs = np.fft.rfftfreq(len(x), 1 / SR)
    gain = np.ones_like(freqs)
    if lo is not None:
        gain *= 1.0 / (1.0 + (lo / np.maximum(freqs, 1e-3)) ** (2 / slope))
    if hi is not None:
        gain *= 1.0 / (1.0 + (freqs / hi) ** (2 / slope))
    return np.fft.irfft(spec * gain, len(x))


def stereo(x):
    return np.stack([x, x], axis=1)


def add(buf, sig, t0, gain=1.0, pan=0.0):
    """Mix mono or stereo signal into buf at time t0 (seconds). pan -1..1."""
    i0 = int(t0 * SR)
    if sig.ndim == 1:
        left = np.cos((pan + 1) * np.pi / 4)
        right = np.sin((pan + 1) * np.pi / 4)
        sig = np.stack([sig * left, sig * right], axis=1)
    n = min(len(sig), len(buf) - i0)
    if n > 0 and i0 >= 0:
        buf[i0:i0 + n] += sig[:n] * gain


def riser(dur, f0=300, f1=5200, gain=1.0):
    n = int(dur * SR)
    t = np.linspace(0, 1, n)
    noise = rng.standard_normal(n)
    # sweep by crossfading filtered versions
    freqs = np.geomspace(f0, f1, 5)
    idx = t * (len(freqs) - 1)
    out = np.zeros(n)
    for k, f in enumerate(freqs):
        w = np.clip(1 - np.abs(idx - k), 0, 1)
        band = fft_filter(noise, lo=f * 0.6, hi=f * 1.6, slope=0.2)
        out += band * w
    env = (t ** 2.4) * np.clip((1 - t) * 60, 0, 1)
    return out * env * gain


def whoosh(dur=0.7, gain=0.5):
    n = int(dur * SR)
    t = np.linspace(0, 1, n)
    noise = rng.standard_normal(n)
    band = fft_filter(noise, lo=500, hi=5200, slope=0.22)
    env = np.sin(np.pi * t) ** 2.2
    return band * env * gain


def sub_boom(dur=1.8, f0=62, f1=30, gain=0.9):
    n = int(dur * SR)
    t = np.arange(n) / SR
    f = f1 + (f0 - f1) * np.exp(-t * 5.0)
    phase = 2 * np.pi * np.cumsum(f) / SR
    env = np.exp(-t * 2.6) * np.clip(t * 90, 0, 1)
    return np.sin(phase) * env * gain


def impact_noise(dur=1.4, gain=0.5):
    n = int(dur * SR)
    t = np.arange(n) / SR
    noise = rng.standard_normal(n)
    low = fft_filter(noise, hi=900, slope=0.22)
    env = np.exp(-t * 3.4)
    return low * env * gain


def shimmer(dur=1.6, notes=(1568, 2093, 2637, 3136), gain=0.18):
    n = int(dur * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    for i, f in enumerate(notes):
        out += np.sin(2 * np.pi * f * t) * np.exp(-t * (3.0 + i * 0.6)) * (0.9 ** i)
    attack = np.clip(t * 90, 0, 1)
    return out * attack * gain / len(notes) * 2.2


def tick(dur=0.06, gain=0.2, freq=1800):
    n = int(dur * SR)
    t = np.arange(n) / SR
    noise = rng.standard_normal(n)
    band = fft_filter(noise, lo=freq * 0.7, hi=freq * 1.5, slope=0.2)
    return band * np.exp(-t * 90) * gain * 3


def build_sd():
    sd = np.zeros((N, 2), dtype=np.float64)
    # Scene transition whooshes + soft thumps before each cut.
    for i, b in enumerate(B[1:-1]):
        add(sd, riser(0.75, 260, 3600, 0.16), b - 0.75, 1.0, pan=-0.18 if i % 2 else 0.18)
        add(sd, whoosh(0.65, 0.42), b - 0.28, 1.0)
        add(sd, sub_boom(0.9, 58, 34, 0.36), b - 0.02, 1.0)
    # Main hits.
    add(sd, sub_boom(2.4, 68, 28, 0.95), 0.0, 1.0)
    add(sd, impact_noise(1.8, 0.5), 0.0, 1.0)
    add(sd, sub_boom(2.0, 64, 30, 0.8), 6.6, 1.0)
    add(sd, sub_boom(2.2, 66, 28, 0.95), B[7] - 0.02, 1.0)
    add(sd, impact_noise(1.6, 0.46), B[7], 1.0)
    add(sd, sub_boom(2.6, 70, 26, 1.05), B[10] - 0.02, 1.0)
    add(sd, impact_noise(2.0, 0.55), B[10], 1.0)
    add(sd, shimmer(2.0, gain=0.20), B[10] + 0.05, 1.0, pan=0.1)
    add(sd, sub_boom(1.8, 62, 30, 0.7), 84.8, 1.0)
    add(sd, sub_boom(3.0, 70, 24, 1.1), B[11] - 0.02, 1.0)
    add(sd, impact_noise(2.4, 0.6), B[11], 1.0)
    add(sd, shimmer(2.6, notes=(1175, 1568, 2349, 2960), gain=0.22), B[11] + 0.08, 1.0, pan=-0.08)
    # Long risers into the war and boss beats.
    add(sd, riser(2.0, 140, 4200, 0.34), B[7] - 2.0, 1.0)
    add(sd, riser(1.8, 160, 4600, 0.36), B[10] - 1.8, 1.0)
    add(sd, riser(1.4, 150, 3800, 0.28), B[11] - 1.4, 1.0)
    add(sd, riser(1.6, 180, 3600, 0.26), B[9] - 1.6, 1.0)
    # UI feedback accents timed to real on-screen actions.
    add(sd, tick(0.07, 0.16, 2200), 6.6 + 6.8, 1.0)               # Found my empire click
    add(sd, shimmer(1.2, notes=(1319, 1976, 2637), gain=0.115), 21.2 + 2.25, 1.0, pan=0.2)  # Do it now
    add(sd, tick(0.06, 0.13, 1700), 30.2 + 3.1, 1.0)               # Start job click
    add(sd, shimmer(1.5, notes=(1175, 1760, 2349, 2960, 3520), gain=0.16), 38.8 + 2.3, 1.0, pan=0.15)  # Collect income
    add(sd, tick(0.06, 0.13, 1900), 46.8 + 2.7, 1.0)               # Claim click
    add(sd, shimmer(1.8, notes=(880, 1319, 1760, 2637), gain=0.2), 46.8 + 4.7, 1.0, pan=0.1)  # District claimed
    add(sd, sub_boom(1.2, 60, 32, 0.5), 46.8 + 4.6, 1.0)
    add(sd, sub_boom(2.0, 62, 28, 0.8), 55.2 + 4.05, 1.0)          # District taken (Old Town Row)
    add(sd, shimmer(2.0, notes=(988, 1480, 1976, 2960), gain=0.18), 55.2 + 4.2, 1.0, pan=-0.2)
    add(sd, sub_boom(1.8, 60, 30, 0.8), 62.8 + 4.25, 1.0)          # Raid lands
    add(sd, tick(0.07, 0.14, 1400), 70.8 + 0.9, 1.0)
    add(sd, tick(0.07, 0.14, 1600), 70.8 + 4.7, 1.0)
    add(sd, tick(0.07, 0.14, 1800), 70.8 + 8.3, 1.0)
    add(sd, shimmer(2.0, notes=(1175, 1760, 2349, 3520), gain=0.16), 70.8 + 8.4, 1.0, pan=0.12)
    add(sd, shimmer(2.2, notes=(1319, 1976, 2637, 3951), gain=0.2), 80.2 + 0.3, 1.0, pan=0.05)
    return sd


def reverb_ir(seconds=2.4, decay=3.2, seed=7):
    r = np.random.default_rng(seed)
    n = int(seconds * SR)
    t = np.arange(n) / SR
    ir = r.standard_normal((n, 2)) * np.exp(-t * decay)[:, None]
    ir[: int(0.012 * SR)] *= 0.05
    # soften highs
    for c in range(2):
        ir[:, c] = fft_filter(ir[:, c], hi=5200, slope=0.3)
    ir /= np.sqrt((ir ** 2).sum(axis=0)).max()
    return ir


def convolve_stereo(x, ir):
    n = len(x) + len(ir) - 1
    size = 1 << (n - 1).bit_length()
    out = np.zeros((len(x), 2), dtype=np.float64)
    for c in range(2):
        X = np.fft.rfft(x[:, c], size)
        H = np.fft.rfft(ir[:, c], size)
        y = np.fft.irfft(X * H, size)[: len(x)]
        out[:, c] = y
    return out


def soft_limit(x, ceiling=0.92):
    return np.tanh(x / ceiling) * ceiling


def main():
    if len(sys.argv) < 3:
        print("usage: score.py <soundfont.sf2> <out.wav>")
        sys.exit(2)
    sf2, out_path = sys.argv[1], sys.argv[2]
    print("rendering MIDI through SoundFont...")
    events = build_cues()
    music = render_midi(events, sf2)
    print("music peak", float(np.abs(music).max()))
    # Fade the very ends of the music bus.
    t = np.arange(N) / SR
    music *= np.clip((DURATION - t) / 1.6, 0, 1)[:, None] ** 1.2
    print("building sound design...")
    sd = build_sd()
    # Reverb: hall on music, shorter room on SFX.
    ir_hall = reverb_ir(2.6, 2.6, 11)
    ir_sfx = reverb_ir(1.6, 4.2, 23)
    wet_music = convolve_stereo(music, ir_hall)
    wet_sd = convolve_stereo(sd, ir_sfx)
    mix = music * 0.86 + wet_music * 0.26 + sd * 0.92 + wet_sd * 0.22
    # Master: gentle high-pass, glue compression via soft knee, limiter.
    for c in range(2):
        mix[:, c] = fft_filter(mix[:, c], lo=24, hi=15500, slope=0.3)
    # Normalise RMS then limit.
    peak = np.abs(mix).max()
    print("pre-master peak", float(peak))
    mix = mix / peak * 1.85
    mix = soft_limit(mix, 0.93)
    # Final fades.
    mix *= np.clip(t / 0.35, 0, 1)[:, None] * np.clip((DURATION - t) / 1.1, 0, 1)[:, None]
    peak = np.abs(mix).max()
    print("master peak", float(peak))
    pcm = np.clip(mix * 32767.0, -32768, 32767).astype(np.int16)
    with wave.open(out_path, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())
    # Section loudness report
    for i in range(len(B) - 1):
        a, b = int(B[i] * SR), int(B[i + 1] * SR)
        seg = mix[a:b]
        rms = float(np.sqrt((seg ** 2).mean()))
        print(f"section {i + 1:2d} {B[i]:5.1f}-{B[i + 1]:5.1f}s  rms={20 * np.log10(max(rms, 1e-9)):6.1f} dBFS  peak={20 * np.log10(max(np.abs(seg).max(), 1e-9)):6.1f} dBFS")
    print("wrote", out_path)


if __name__ == "__main__":
    main()
