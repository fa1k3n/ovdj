#include "hid.h"

#include <algorithm>

namespace Hid {
namespace {
int users = 0; // guarded by lock()
}

QMutex &lock() {
    static QMutex m;
    return m;
}

bool begin() {
    QMutexLocker l(&lock());
    if (users == 0 && hid_init() != 0)
        return false;
    ++users;
    return true;
}

void end() {
    QMutexLocker l(&lock());
    if (--users == 0)
        hid_exit();
}

QList<Unit> units(const QString &kind, unsigned short vendor, unsigned short product, bool (*known)(unsigned short)) {
    QList<Unit> all;
    QList<Devices::Unit> ids;
    hid_device_info *first = hid_enumerate(vendor, product);
    for (hid_device_info *d = first; d; d = d->next) {
        const QString serial = d->serial_number ? QString::fromWCharArray(d->serial_number).trimmed() : QString();
        // some systems list a device once for each of its parts
        const bool again = !serial.isEmpty() && std::any_of(all.cbegin(), all.cend(), [&](const Unit &u) { return u.serial == serial; });
        if (again || (known && !known(d->product_id)))
            continue;
        ids << Devices::Unit{QString::fromUtf8(d->path), serial, int(all.size())};
        all << Unit{d->path, d->product_id, serial};
    }
    hid_free_enumeration(first);
    for (const Devices::Unit &u : Devices::numbered(kind, ids))
        all[u.at].serial = u.serial;
    return all;
}
} // namespace Hid
