# Melon Discord brand assets

Melon Discord is a personal macOS build based on Serein. Its own mark is the Melon: a
pixel-art isometric melon cube in flat greens, rind and flesh red on a 96×96 grid with
`shape-rendering="crispEdges"`. These files are Melon design assets, not Apple, Discord or any
other vendor's branding, and no third-party font is embedded in them.

## Melon mark

- `melon-mark.svg` — canonical transparent vector master: 192 flat-colour polygons, no
  embedded raster, text, filter or external reference.
- `melon-icon-1024.png` — 1024×1024 full-bleed `#080c09` plate with the mark drawn at 864 px,
  centred. Use it where the platform applies its own mask.
- `melon-icon-rounded-1024.png` — 1024×1024 transparent canvas with an 824×824 rounded plate
  (185 px corner radius) and the mark at 672 px. `crates/ui/src/icons.rs` embeds this as the
  tint-free `paint_brand` texture for the sign-in, loading and About surfaces.
- `packaging/macos/MelonDiscord.icns` — the packaged macOS icon, built with `sips` and
  `iconutil` from the rounded render.

Every vertex is on a multiple of 3 units in the 96-unit box, so rasterise at 96 × integer
scales to keep the edges crisp. The delivered PNGs were rendered by tracing the SVG polygons
with Pillow, because no SVG rasteriser was installed on the owner's machine. Any subsequent
render should use the SVG as the source, not the PNGs.

## Legacy Serein assets (still referenced)

The tinted icon atlas and both menu-bar trays still use the upstream Serein silhouette. Keep
these files until those references move:

- `serein-mark.svg` — solid white chat-wave silhouette. `tools/generate-icons.py` rasterises it
  into the shared atlas as `serein-mark`, which the interface tints at draw time; the Linux tray
  recolours the same SVG.
- `serein-tray.png` — 72×72 black-on-transparent render of `serein-mark.svg`, embedded by
  `crates/platform` as the macOS menu bar template image. macOS tints it per appearance, so only
  its alpha is used.
- `serein.svg`, `serein-flat.svg` and `serein-1024.png` — the upstream colour plate and preview.
  They are kept for provenance and are not referenced by the application.

## Palette

Melon mark: on-void background `#080c09`; greens `#152b12`, `#1c3b19`, `#23491f`, `#2e531e`,
`#4e8b32`, `#557d2f`, `#8fd14f`; flesh `#892736`, `#b13c4b`; rind `#bec4a9`; outline `#150e09`.

The interface accent (`design::DEFAULT_PRIMARY_RGB`, `#1a72e8`) is unchanged from upstream and
is tuned so white text on it keeps a 4.5:1 contrast ratio.
