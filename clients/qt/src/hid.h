#pragma once
// hidapi is used from two threads, the Stream Deck's and the jog wheel's (#384). Reading and writing a device of one's own
// needs nothing, but starting, looking for devices, opening one and ending touch what the whole library shares.

#include "devices.h"

#include <QMutex>
#include <hidapi.h>

namespace Hid {
/// Held while devices are looked for and opened.
QMutex &lock();
/// Starts the library for one more user; false when USB HID cannot be used. Each begin() that was true has its end().
bool begin();
void end();

/// One that is plugged in: where it is, what kind it is, and what it is known by.
struct Unit {
    QByteArray path;
    unsigned short product;
    QString serial;
};
/// Those of `vendor` (and `product`, 0 for any) that `known` says yes to. lock() is held by the caller, after begin().
QList<Unit> units(const QString &kind, unsigned short vendor, unsigned short product, bool (*known)(unsigned short) = nullptr);
} // namespace Hid
