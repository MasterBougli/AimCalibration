# Licences des bibliothèques tierces

La lecture du DPI sous Windows utilise les interfaces HID de Windows via `windows-sys`. Les références publiques ayant servi à identifier les périphériques et les formats de rapports comprennent [OpenRazer](https://github.com/openrazer/openrazer), [ckb-next](https://github.com/ckb-next/ckb-next), [libratbag](https://github.com/libratbag/libratbag) et les [pilotes HID ROCCAT du noyau Linux](https://github.com/torvalds/linux/tree/v6.6/drivers/hid). Les modèles et variantes reconnus figurent dans le [README](README.md#souris-compatibles-avec-la-lecture-matérielle).

Aim Calibration utilise les bibliothèques open source suivantes. Elles restent la propriété de leurs auteurs respectifs et sont soumises à leurs propres licences. Elles sont utilisées sous la licence MIT lorsque plusieurs licences sont proposées, sauf `foldhash` et `zlib-rs`, utilisées sous licence Zlib.

| Bibliothèque | Version | Licence |
| --- | --- | --- |
| macroquad | 0.4.16 | MIT OR Apache-2.0 |
| macroquad_macro | 0.1.8 | MIT OR Apache-2.0 |
| miniquad | 0.4.11 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| winapi | 0.3.9 | MIT OR Apache-2.0 |
| glam | 0.27.0 | MIT OR Apache-2.0 |
| fontdue | 0.9.5 | MIT OR Apache-2.0 OR Zlib |
| ttf-parser | 0.25.1 | MIT OR Apache-2.0 |
| image | 0.24.9 | MIT OR Apache-2.0 |
| png | 0.17.16 | MIT OR Apache-2.0 |
| quad-rand | 0.2.3 | MIT |
| hashbrown | 0.15.5 | MIT OR Apache-2.0 |
| foldhash | 0.1.5 | Zlib |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| flate2 | 1.1.11 | MIT OR Apache-2.0 |
| miniz_oxide | 0.8.9 / 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| zlib-rs | 0.6.8 | Zlib |
| crc32fast | 1.5.4 | MIT OR Apache-2.0 |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 |
| simd-adler32 | 0.3.10 | MIT |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| color_quant | 1.1.0 | MIT |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| libm | 0.2.16 | MIT |
| core_maths | 0.1.1 | MIT |
| byteorder | 1.5.0 | Unlicense OR MIT |
| allocator-api2 | 0.2.21 | MIT OR Apache-2.0 |
| equivalent | 1.0.3 | MIT OR Apache-2.0 |
| bitflags | 1.3.2 | MIT OR Apache-2.0 |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| autocfg | 1.5.1 | MIT OR Apache-2.0 |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| quad-snd | 0.2.8 | MIT OR Apache-2.0 |
| lewton | 0.9.4 | MIT OR Apache-2.0 |
| ogg | 0.7.1 | BSD-3-Clause |

La police d'affichage (Segoe UI) n'est pas incluse : elle est chargée depuis l'installation de Windows de l'utilisateur.

## Licence MIT

```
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

## Licence BSD-3-Clause

La bibliothèque `ogg` est sous licence BSD à 3 clauses : redistribution autorisée à condition de conserver la notice de copyright, de reproduire cette notice dans la documentation, et de ne pas utiliser le nom des auteurs pour promouvoir un produit dérivé sans autorisation écrite. Le logiciel est fourni sans garantie.

## Licence Zlib

```
This software is provided 'as-is', without any express or implied warranty.
In no event will the authors be held liable for any damages arising from the
use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not
   claim that you wrote the original software. If you use this software in a
   product, an acknowledgment in the product documentation would be
   appreciated but is not required.
2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.
3. This notice may not be removed or altered from any source distribution.
```
