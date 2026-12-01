# Design

<!-- impeccable:design-schema 1 -->

## Surface

The primary SciRes interface is an Operate-mode desktop workbench for Julia-first scientific
programming. It treats familiar IDE affordances as the anchor and keeps runtime state visible
without reducing the editor to a dashboard.

## Palette

- `--background`: `#0F1117`
- `--surface`: `#161922`
- `--raised`: `#1E2230`
- `--border`: `#2A2F3E`
- `--text`: `#E6E8EF`
- `--muted`: `#8B91A5`
- `--accent`: `#4F8CFF`
- `--success`: `#3FB950`
- `--warning`: `#D29922`
- `--danger`: `#F85149`

The dark palette is the default for a low-light, task-intensive desktop scene. The existing
light palette uses the same semantic roles with light surfaces.

## Typography

Use the platform system stack for labels, controls, headings, and prose. Code and structured
measurements use Cascadia Mono or the best available fixed-width fallback.

## Layout

- Top title bar: 42 px
- Command bar: 46 px
- Left explorer: 230 px (145 px in the compact workspace)
- Right Variable Explorer and Plots panel: 320 px (205 px compact)
- Center editor: flexible
- Bottom console: 38% of the workspace

The workspace follows a docked scientific-IDE pattern: project files and an outline on the
left, a tabbed source editor in the center, a Variable Explorer table above Plots on the
right, and Console/Debugger/Transfers below the editor. Variable names, types, and sizes
remain scannable in a compact table; its filter narrows the visible variables. Numeric
sample previews offer selectable Viridis, Cividis, Inferno, grayscale, or uncolored heatmaps.
The explorer remains script-oriented and the toolbar provides direct script and environment selection.

## Menus and Commands

The desktop title bar exposes File, Edit, View, Run, Kernel, Environment, and Help menus. A
compact application menu replaces those labels at narrow widths. Project, runtime, and script
selectors live beside the Run controls. Explorer, Variables, and Plots each have contextual
menus for their panel-specific tasks. Menus are keyboard dismissible and expose shortcut labels.

At narrower widths, retain the three-column scientific layout with compact dock widths and
shortened toolbar selectors rather than changing the editor into a fluid page.

## Components

Use standard IDE buttons, tabs, text fields, dialogs, status indicators, trees, and tables.
Accent color belongs to selection and primary execution actions. State indicators pair text
or icons with color.

## Interaction

- Run starts a visible 900 ms running state and then returns the kernel to ready.
- Interrupt stops an active run and remains disabled while idle.
- Restart visibly enters restarting before restoring ready.
- Variable selection updates the bounded preview.
- Tab switches preserve familiar IDE panel behavior.
- Theme, layout, clear-console, and transfer controls provide immediate feedback.
- Script selection, creation, and local prototype saves update editor tabs and file rows.
- Kernel, variable, plot, and environment controls visibly distinguish sample UI behavior
  from integrations that are not wired to a runtime.
