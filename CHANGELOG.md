# Changelog

Release notes for the latest version of Zanbaq. Notes for earlier versions are on the [Releases page](https://github.com/khalidt/Zanbaq/releases).

## v4.0.0

### Highlights
- **Zanbaq - Visualizing the DNA of the Digital World.**
- Clearer names for the two kinds of picture:
  - **Digitalprint** identifies a file, folder or app through its hash.
  - **Dataprint** holds the item's actual data, so it can be recovered exactly. A **Deep Dataprint** holds an item of any size and also shows its Digitalprint.
  - **Fileprint** means either one, as in **Create Fileprint** and **Recover from Fileprint**.
- In step 1, the choice is now **Digitalprint** or **Dataprint**. Command line: `zanbaq digitalprint` (or `fp`) and `zanbaq encode` (or `dataprint`). Dataprint files are saved as `NAME.dataprint.png`.
- The Dataprint save window now looks like the Digitalprint one: file type, size, a preview with the item's details, then the picture's size. Dataprint shapes are shown smoothly on screen.
- New **Poly lily** style, now 46 in all: a lily on its stem with buds and leaves, drawn as glassy surfaces with a low-poly mesh of glowing points. Each glowing point is a 1 bit of the hash, and the colours come from the hash: blue, graphite on white, violet, teal, gold or rose.
- **Gold lily** and **Line lily**: one to three lilies with 5 to 9 petals, set by the hash and the item's size. They are also Dataprint looks, now 46 in all.
- A list of third-party licenses comes with every download and opens from **About**. The LICENSE file holds the official PolyForm Noncommercial License 1.0.0 text.
- All compression (Zstandard, xz and Brotli) is built into the program. Nothing extra has to be installed.
