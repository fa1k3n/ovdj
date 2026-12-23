// The names people see, in one place (#254): change them here, and the web screen, the desktop app (clients/qt/CMakeLists.txt)
// and the engine (names/) say the new ones. Programs, packages, services and folders keep theirs.
// The first three values are read by other languages too: one per line, in single quotes.
'use strict';
const PRODUCT = 'OV DJ';
const LONG_NAME = 'On Venue DJ';
const PROTOCOL = 'OVCP';
const NAMES = { product: PRODUCT, long: LONG_NAME, desktop: PRODUCT + ' Desktop', web: PRODUCT + ' Web', engine: PRODUCT + ' Engine', protocol: PROTOCOL };
if (typeof module !== 'undefined') module.exports = NAMES;
