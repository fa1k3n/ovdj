#pragma once
// hidapi is used from two threads, the Stream Deck's and the jog wheel's (#384). Reading and writing a device of one's own
// needs nothing, but starting, looking for devices, opening one and ending touch what the whole library shares.

#include <QMutex>
#include <hidapi.h>

namespace Hid {
/// Held while devices are looked for and opened.
QMutex &lock();
/// Starts the library for one more user; false when USB HID cannot be used. Each begin() that was true has its end().
bool begin();
void end();
} // namespace Hid
