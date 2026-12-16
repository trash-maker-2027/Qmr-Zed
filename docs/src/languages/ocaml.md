---
title: OCaml
description: Configure OCaml language support in QMR Zed.
---

# OCaml

OCaml support is available through the [OCaml extension](https://github.com/zed-extensions/ocaml).

- Tree-sitter: [tree-sitter/tree-sitter-ocaml](https://github.com/tree-sitter/tree-sitter-ocaml)
- Language Server: [ocaml/ocaml-lsp](https://github.com/ocaml/ocaml-lsp)

## Setup Instructions

If you have the development environment already set up, you can skip to [Launching QMR Zed](#launching-qmr-zed)

### Using Opam

Opam is the official package manager for OCaml and is highly recommended for getting started with OCaml. To get started using Opam, please follow the instructions provided [here](https://ocaml.org/install).

Once you install opam and set up a switch with your development environment as per the instructions, you can proceed.

### Launching QMR Zed

By now you should have `ocamllsp` installed, you can verify so by running

```sh
ocamllsp --help
```

in your terminal. If you get a help message, you're good to go. If not, please revisit the installation instructions for `ocamllsp` and ensure it's properly installed.

Start QMR Zed from the terminal that has your OCaml environment. If `qmrzed` isn't on your PATH, see [CLI installation](../reference/cli.md#installation).

Once you have the cli, simply from a terminal, navigate to your project and run

```sh
qmrzed .
```

You should now have QMR Zed running with OCaml support, with no additional setup required.
