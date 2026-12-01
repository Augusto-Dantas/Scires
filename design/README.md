# Workbench design prototype

This folder contains the standalone SciRes workbench evaluation UI:

- [`index.html`](index.html) — workbench structure and dialogs
- [`styles.css`](styles.css) — themes, dock layout, variable heatmaps
- [`script.js`](script.js) — prototype menus and interactions

The UI uses illustrative sample values. Kernel execution, project management, and variable
transfers are not connected to the SciRes Rust crates. Product and visual context are kept
in the repository-root [`PRODUCT.md`](../PRODUCT.md) and [`DESIGN.md`](../DESIGN.md).

## Useful scientific-workbench patterns

- **Spyder:** variable search and sorting, type/size/value previews, array and DataFrame
  heatmaps, selectable Matplotlib color maps, and global or per-column scaling. Very large
  arrays can disable heatmaps for performance.
- **MATLAB:** a workspace table with variable names, values, dimensions, memory size, and
  class; double-click opens data in the Variable Editor.
- **GNU Octave:** dedicated Workspace, Command History, and File Browser windows that can
  be raised and focused from commands.
- **Scilab:** sortable variable columns, type/prefix filtering, type and dimension tooltips,
  filtering predefined variables, and double-click access to the matrix editor.

Good future fits for SciRes are live runtime synchronization, sortable metadata columns,
filters by kernel and type, detailed matrix editing, and per-column heatmap scaling.

## References

- [Spyder Variable Explorer](https://docs.spyder-ide.org/current/panes/variableexplorer.html)
- [MATLAB Workspace Browser](https://www.mathworks.com/help/matlab/matlab_env/workspace-browser.html)
- [GNU Octave Workspace Windows](https://docs.octave.org/latest/Octave-Workspace-Windows.html)
- [Scilab Variable Browser](https://help.scilab.org/docs/2025.1.0/en_US/browsevar.html)
- [Scilab Variable Editor](https://help.scilab.org/docs/2025.1.0/en_US/editvar.html)
