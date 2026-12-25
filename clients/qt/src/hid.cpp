#include "hid.h"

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
} // namespace Hid
