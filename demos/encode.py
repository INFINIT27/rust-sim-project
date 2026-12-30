"""Make a film of a demo's frames with Blender, which has the encoder built in.

    blender --background --factory-startup --python demos/encode.py -- <frames> <film.mp4>

H.264 in an .mp4, at the sixty frames a second a demo is played at (`DEMO_FRAME_S`)."""
import os
import sys
import traceback

import bpy

RATE = 60


def encode(frames, film):
    names = sorted(n for n in os.listdir(frames) if n.endswith(".png"))
    if not names:
        raise SystemExit("there are no frames in " + frames)
    scene = bpy.context.scene
    editor = scene.sequence_editor_create()
    # The list of strips was renamed between versions of Blender.
    strips = editor.strips if hasattr(editor, "strips") else editor.sequences
    strip = strips.new_image("frames", os.path.join(frames, names[0]), 1, 1)
    for name in names[1:]:
        strip.elements.append(name)
    first = bpy.data.images.load(os.path.join(frames, names[0]))
    render = scene.render
    render.resolution_x, render.resolution_y = first.size
    render.resolution_percentage = 100
    render.fps, render.fps_base = RATE, 1.0
    scene.frame_start, scene.frame_end = 1, len(names)
    # The frames are as they were on the screen, and stay so.
    scene.view_settings.view_transform = "Standard"
    scene.sequencer_colorspace_settings.name = "sRGB"
    render.dither_intensity = 0.0
    if hasattr(render.image_settings, "media_type"):
        render.image_settings.media_type = "VIDEO"
    render.image_settings.file_format = "FFMPEG"
    render.ffmpeg.format = "MPEG4"
    render.ffmpeg.codec = "H264"
    render.ffmpeg.constant_rate_factor = "LOW"
    render.ffmpeg.ffmpeg_preset = "GOOD"
    render.ffmpeg.gopsize = 120
    render.ffmpeg.audio_codec = "NONE"
    render.use_file_extension = False
    render.filepath = film
    bpy.ops.render.render(animation=True)


if "--" in sys.argv:
    frames, film = (os.path.abspath(p) for p in sys.argv[sys.argv.index("--") + 1:][:2])
    try:
        encode(frames, film)
        said = "ok"
    except BaseException:
        said = traceback.format_exc()
    # Blender's launcher on Windows shows nothing and does not wait, so the outcome is a file.
    with open(film + ".log", "w", encoding="utf-8") as log:
        log.write(said)
