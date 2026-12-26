# Text Art for VioletOS

**Draw pictures with text.**

Tap the **ⓘ** button at the top right of the main screen for a short guide with examples. Scroll to read more. Tap Back or swipe right from the left edge to return.

<img src="preview.png" width="245" alt="Text Art in Violet Agent Preview"> <img src="guide.png" width="245" alt="First steps in the Text Art guide">

[Download v0.2.0](https://github.com/padresb/ascii/releases/tag/v0.2.0) · [VioletOS mission #189](https://github.com/Immortal-Protocols/VioletOS/issues/189)

The two screens above are from the AArch64 build in Violet Agent Preview. All 18 host tests passed. The guide works offline and requires no additional permissions.

## Get started

Sketch a flowchart, label its branches and open the result in a terminal. The 19-column, 16-row canvas stays fully visible while you type. Start with **Box**, or choose **Files → Open example** for an editable diagram.

<details><summary>Earlier examples from v0.1.0</summary>

<img src="diagram.png" width="295" alt="A colored flowchart with Start, Ready, Edit and Ship boxes"> <img src="typing.png" width="295" alt="A text cursor inside the Ready box above the Violet keyboard">

</details>

## Draw

- **Box** previews a rectangle as you drag between opposite corners. **Line** follows your finger. Crossing another line joins the wires, and starting a line on a box edge makes a tee.
- **Arrow** draws a straight or elbow connector. Drag to a box edge and leave at least one free cell before the edge for the arrowhead.
- Pick an ink and tap a palette symbol to stamp arrows, shading, nodes and circuit symbols. Drag to repeat. **Erase** removes cells and disconnects adjacent wires.
- **Type** opens Violet’s keyboard. Tap a starting cell or use the four arrows. Each character replaces one cell and advances the cursor with a subtle tick. Return goes to the same starting column on the next row. Backspace clears the preceding cell. The final cell stops further typing until you reposition the cursor.
- **Undo** and **Redo** cover up to 32 edits per session. A complete drag counts as one edit.

## Keep and export

**Save** creates a fresh UTF-8 file such as `/data/ascii/0001.txt`. Each row has 19 characters including spaces, followed by a newline. A matching `.ink` companion restores colors in Text Art. **Files** opens a saved drawing for editing without changing the original. **Export** writes a numbered `.ans` file with ANSI foreground colors and a reset at each line ending. Exact shades depend on the terminal.

Each edit updates one of two alternating drafts. The app restores the newest complete draft at launch. Before opening another drawing or starting a new one, Text Art saves a copy of modified work. A failed save keeps the current drawing open. On runtimes unable to create the app directory, files use the flat `/data/ascii.` prefix.

Each cell holds one Unicode scalar. Use single-column glyphs and a monospaced terminal for alignment. Wide or combining characters can display differently. Text Art accepts smaller grids and pads them with spaces. It refuses invalid UTF-8, control characters in cells, extra rows or columns and files larger than 4 KiB.

## Build and test

Place this repository at `apps/ascii` in a Violet Agent Rust workspace. From the workspace root run

```sh
cargo test --offline -p ascii
./build ascii
```

The host tests cover all 16 junction masks, touch gestures, editing, the keyboard, UTF-8 and ANSI output, color restoration, storage failures and interrupted drafts. To capture the canvas renders above, set `ASCII_FRAMES` to an existing absolute output directory when running the tests. The renderer writes 720 × 1600 BMP files.

The AArch64 executable passed Violet’s build checks. The earlier examples are host renders. Physical touch behavior, haptics and device storage remain unverified. The app requests no network access.

Built by [@padresb](https://github.com/padresb) for [Immortal-Protocols/VioletOS#189](https://github.com/Immortal-Protocols/VioletOS/issues/189).
