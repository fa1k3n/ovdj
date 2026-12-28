#include "covers.h"
#include "ovcpclient.h"
#include "ovcpline.h"

#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QUrl>

ArtCache *ArtCache::instance() {
    static ArtCache cache;
    return &cache;
}

bool ArtCache::ready(const QString &url) {
    {
        QMutexLocker l(&m_lock);
        if (m_images.contains(url))
            return true;
        if (url.isEmpty() || m_asked.contains(url))
            return false;
        m_asked.insert(url);
    }
    if (url.startsWith("data:")) {
        // data:image/png;base64,…: here at once, but told later, as a fetched one is (ready() runs inside bindings)
        const QByteArray data = QByteArray::fromBase64(url.section(',', 1).toLatin1());
        const QImage img = QImage::fromData(data);
        QMetaObject::invokeMethod(this, [this, url, img] { keep(url, img); }, Qt::QueuedConnection);
        return false;
    }
    if (!m_net)
        m_net = new QNetworkAccessManager(this);
    QNetworkRequest req{QUrl(url)};
    req.setTransferTimeout(15000);
    QNetworkReply *r = m_net->get(req);
    connect(r, &QNetworkReply::finished, this, [this, r, url] {
        r->deleteLater();
        if (r->error() != QNetworkReply::NoError) {
            qWarning("cover %s: %s", qPrintable(url), qPrintable(r->errorString()));
            return; // not asked again until the app starts again: the made-up cover stays
        }
        keep(url, QImage::fromData(r->readAll()));
    });
    return false;
}

void ArtCache::put(const QString &url, const QByteArray &data) {
    const int most = 640;
    const QImage img = QImage::fromData(data);
    keep(url, img.width() > most || img.height() > most ? img.scaled(most, most, Qt::KeepAspectRatio, Qt::SmoothTransformation) : img);
}

void ArtCache::keep(const QString &url, const QImage &img) {
    if (img.isNull())
        return;
    {
        QMutexLocker l(&m_lock);
        m_images.insert(url, img);
    }
    ++m_rev;
    emit changed();
}

QImage ArtCache::image(const QString &url) const {
    QMutexLocker l(&m_lock);
    return m_images.value(url);
}

Covers::Covers(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {
    connect(ArtCache::instance(), &ArtCache::changed, this, &Covers::changed);
    connect(client, &OvcpClient::event, this, [this](const QString &name) {
        if (name == "MEDIA")
            m_asked.clear(); // a file may have a cover now
    });
}

bool Covers::ready(const QString &url) {
    ArtCache *cache = ArtCache::instance();
    if (!url.startsWith("clip:"))
        return cache->ready(url);
    if (!cache->image(url).isNull())
        return true;
    if (!m_client->connected() || m_asked.contains(url))
        return false;
    m_asked.insert(url); // once: a file without one keeps its made-up cover
    m_client->request("THUMBNAIL RETRIEVE " + OvcpLine::quote(url.mid(5)), [url](const OvcpMessage &m) {
        if (m.ok())
            ArtCache::instance()->put(url, QByteArray::fromBase64(m.body.value(0).toLatin1()));
    });
    return false;
}

int Covers::rev() const { return ArtCache::instance()->rev(); }
