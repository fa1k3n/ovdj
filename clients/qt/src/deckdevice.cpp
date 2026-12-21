#include "deckdevice.h"

#include "deckkeys.h"
#include "deckrender.h"

#include <QMetaObject>
#include <hidapi.h>

namespace {
constexpr unsigned short Vendor = 0x0fd9;
// the XL, the XL v2 and the XL v2 module: 32 keys of 96 × 96, JPEG turned half round
constexpr unsigned short Products[] = {0x006c, 0x008f, 0x00ba};
constexpr int LookMs = 2000;
/// How long a read waits for a key before the pictures are brought up to date.
constexpr int PollMs = 20;
constexpr int ReportLen = 1024, HeaderLen = 8;
} // namespace

HidDeck::HidDeck(QObject *parent) : DeckDevice(parent) {
    for (int i = 0; i < Deck::Keys; ++i) {
        m_jpeg << QByteArray();
        m_dirty << false;
    }
    m_thread = QThread::create([this] { run(); });
    m_thread->setObjectName("deck");
    m_thread->start();
}

HidDeck::~HidDeck() { close(); }

void HidDeck::setImage(int key, const QImage &image) {
    if (key < 0 || key >= Deck::Keys)
        return;
    const QByteArray jpeg = Deck::deviceJpeg(image);
    QMutexLocker l(&m_lock);
    m_jpeg[key] = jpeg;
    m_dirty[key] = true;
}

void HidDeck::setBrightness(int percent) {
    QMutexLocker l(&m_lock);
    m_brightness = qBound(0, percent, 100);
    m_brightnessDirty = true;
}

void HidDeck::close() {
    if (!m_thread)
        return;
    m_stop = true;
    m_thread->wait();
    delete m_thread;
    m_thread = nullptr;
}

QString HidDeck::problem() const {
    QMutexLocker l(&m_lock);
    return m_problem;
}

static bool isXl(unsigned short pid) {
    return std::find(std::begin(Products), std::end(Products), pid) != std::end(Products);
}

void HidDeck::run() {
    if (hid_init() != 0) {
        QMutexLocker l(&m_lock);
        m_problem = tr("Cannot use USB HID: the Stream Deck is off");
        qWarning("Stream Deck: cannot use USB HID");
        return;
    }
    bool told = false;
    hid_device *dev = nullptr;
    QList<bool> keys(Deck::Keys, false);
    auto setConnected = [this](bool on) {
        m_connected = on;
        QMetaObject::invokeMethod(this, [this, on] { emit connectedChanged(on); }, Qt::QueuedConnection);
    };
    /// Shows the pictures that changed; false when the deck went away.
    auto flush = [&]() -> bool {
        QList<QPair<int, QByteArray>> todo;
        int brightness = -1;
        {
            QMutexLocker l(&m_lock);
            for (int k = 0; k < Deck::Keys; ++k)
                if (m_dirty[k] && !m_jpeg[k].isEmpty()) {
                    todo << qMakePair(k, m_jpeg[k]);
                    m_dirty[k] = false;
                }
            if (m_brightnessDirty) {
                brightness = m_brightness;
                m_brightnessDirty = false;
            }
        }
        if (brightness >= 0) {
            unsigned char buf[32] = {0x03, 0x08, (unsigned char)brightness};
            if (hid_send_feature_report(dev, buf, sizeof buf) < 0)
                return false;
        }
        for (const auto &[key, jpeg] : todo) {
            // the image in reports of 1024 bytes: 02 07, the key, last page or not, this page's length and number
            int page = 0;
            for (qsizetype at = 0; at < jpeg.size(); ++page) {
                const int len = int(std::min<qsizetype>(ReportLen - HeaderLen, jpeg.size() - at));
                unsigned char buf[ReportLen] = {0x02, 0x07, (unsigned char)key, (unsigned char)(at + len == jpeg.size()),
                                                (unsigned char)(len & 0xff), (unsigned char)(len >> 8),
                                                (unsigned char)(page & 0xff), (unsigned char)(page >> 8)};
                memcpy(buf + HeaderLen, jpeg.constData() + at, len);
                if (hid_write(dev, buf, ReportLen) < 0)
                    return false;
                at += len;
            }
        }
        return true;
    };
    auto drop = [&](const char *why) {
        hid_close(dev);
        dev = nullptr;
        setConnected(false);
        qInfo("Stream Deck gone: %s", why);
    };

    while (!m_stop) {
        if (!dev) {
            hid_device_info *all = hid_enumerate(Vendor, 0);
            QByteArray path;
            for (hid_device_info *d = all; d; d = d->next)
                if (isXl(d->product_id)) {
                    path = d->path;
                    break;
                }
            hid_free_enumeration(all);
            if (!path.isEmpty()) {
                dev = hid_open_path(path.constData());
                if (dev) {
                    told = false;
                    {
                        QMutexLocker l(&m_lock);
                        m_problem.clear();
                        // a deck plugged (back) in gets every picture
                        for (int k = 0; k < Deck::Keys; ++k)
                            m_dirty[k] = true;
                        m_brightnessDirty = true;
                    }
                    keys.fill(false);
                    qInfo("Stream Deck XL connected (%s)", path.constData());
                    setConnected(true);
                } else if (!told) {
                    // usually permissions: the udev rule (60-rinkdj-streamdeck.rules) is missing
                    told = true;
                    QMutexLocker l(&m_lock);
                    m_problem = tr("A Stream Deck is plugged in but cannot be opened (is the udev rule installed?)");
                    qWarning("Stream Deck found but cannot be opened");
                }
            }
            if (!dev) {
                for (int waited = 0; waited < LookMs && !m_stop; waited += 100)
                    QThread::msleep(100);
                continue;
            }
        }
        if (!flush()) {
            drop("cannot write");
            continue;
        }
        // key states: 01 00 20 00, then a byte per key
        unsigned char in[4 + Deck::Keys] = {};
        const int n = hid_read_timeout(dev, in, sizeof in, PollMs);
        if (n < 0) {
            drop("cannot read");
            continue;
        }
        if (n > 4 && in[0] != 0)
            for (int k = 0; k < Deck::Keys && 4 + k < n; ++k) {
                const bool down = in[4 + k] != 0;
                if (down != keys[k]) {
                    keys[k] = down;
                    QMetaObject::invokeMethod(this, [this, k, down] { emit key(k, down); }, Qt::QueuedConnection);
                }
            }
    }
    if (dev) {
        // the pictures given last (blank keys at quit) go out before the deck is let go
        flush();
        hid_close(dev);
        m_connected = false;
    }
    hid_exit();
}

FakeDeck::FakeDeck(QObject *parent) : DeckDevice(parent) {
    for (int i = 0; i < Deck::Keys; ++i)
        images << QImage();
}

void FakeDeck::setImage(int key, const QImage &image) {
    if (key >= 0 && key < images.size()) {
        images[key] = image;
        ++sent;
    }
}

void FakeDeck::plug(bool on) {
    if (on == m_connected)
        return;
    m_connected = on;
    emit connectedChanged(on);
}
