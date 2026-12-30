# Third-party notices

The built packages carry `LICENSES.txt`, made by
[`scripts/licenses`](scripts/licenses), with the licences of everything in the
programs, among them the crates, the hyphenation patterns and Rust's standard
library. [`licenses/`](licenses/) holds the texts that the script needs and
finds nowhere else, among them Kobalt's.

Code from others in this repository. The fonts have their licences in
[`fonts/`](fonts/), see [Built-in fonts](docs/fonts.md).

## NickelHook

`kobo/nickelhook/` holds `nh.c`, `NickelHook.h`, `nhplugin.h` and `LICENSE`,
unchanged from
[commit bcd90ba](https://github.com/pgaskin/NickelHook/tree/bcd90ba94d90d22562fb64ef2920ed3323c1dae5).
MIT License, copyright (c) 2020-2025 Patrick Gaskin. The text is in
[`kobo/nickelhook/LICENSE`](kobo/nickelhook/LICENSE).

## Kobalt

The class `AbstractController` in `kobo/plugin/nickel.h` is adapted from
[`nickel_controller.h`][controller] in Kobalt, at commit 288a2bd. Nothing comes
from its engine Blaze.

[controller]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/src/hosts/kobo/common/nickel_controller.h

```text
MIT License

Copyright (c) 2026 Nico Verbruggen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
