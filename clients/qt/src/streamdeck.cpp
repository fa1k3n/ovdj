#include "streamdeck.h"

#include "deckdevice.h"
#include "deckrender.h"
#include "rcpclient.h"
#include "rcpgame.h"
#include "rcprules.h"
#include "settings.h"

StreamDeck::StreamDeck(RcpClient *rcp, RcpGame *game, Settings *settings, QObject *parent)
    : QObject(parent), m_rcp(rcp), m_game(game), m_settings(settings), m_factory(&StreamDeck::defaultDevice) {
    m_ticker.setInterval(TickMs);
    connect(&m_ticker, &QTimer::timeout, this, &StreamDeck::tick);
    connect(m_rcp, &RcpClient::connectedChanged, this, [this] {
        m_held = -1;
        // what was not answered before the connection went is sent again on the next one
        ++m_release;
        m_unanswered = 0;
        emit changed();
        draw();
    });
    connect(m_game, &RcpGame::changed, this, [this] {
        bringBack();
        emit changed();
        draw();
    });
    connect(m_settings, &Settings::deckSkinChanged, this, &StreamDeck::draw);
    connect(m_settings, &Settings::deckAnnounceChanged, this, &StreamDeck::draw);
    connect(m_settings, &Settings::deckLayoutChanged, this, [this] {
        emit changed();
        draw();
    });
    connect(m_settings, &Settings::deckBrightnessChanged, this, [this] {
        if (m_device)
            m_device->setBrightness(m_settings->deckBrightness());
    });
}

StreamDeck::~StreamDeck() { stop(); }

DeckDevice *StreamDeck::defaultDevice() {
    if (qEnvironmentVariable("PUCKSPIN_DECK_DEVICE") == "fake")
        return new FakeDeck;
    return new HidDeck;
}

void StreamDeck::setEnabled(bool on) {
    if (on == enabled())
        return;
    if (!on) {
        stop();
        emit changed();
        return;
    }
    m_device = m_factory();
    m_device->setParent(this);
    connect(m_device, &DeckDevice::connectedChanged, this, [this] {
        m_held = -1;
        // another model may have come: every key is drawn again
        m_shown.clear();
        // a deck unplugged never says its key went up
        announceUp();
        emit changed();
    });
    connect(m_device, &DeckDevice::key, this, &StreamDeck::key);
    m_device->setBrightness(m_settings->deckBrightness());
    m_shown.clear();
    m_held = -1;
    draw();
    m_ticker.start();
    emit changed();
}

void StreamDeck::stop() {
    m_ticker.stop();
    if (!m_device)
        return;
    announceUp();
    m_rcp->flush();
    // the keys go blank first, so the deck does not show a stale state
    const QImage blank = Deck::image(Deck::Face{}, m_settings->deckSkin());
    for (int k = 0; k < Deck::Keys; ++k)
        m_device->setImage(k, blank);
    m_device->close();
    delete m_device.data();
    m_shown.clear();
    m_held = -1;
}

bool StreamDeck::rcpConnected() const { return m_rcp->connected() && m_game->up(); }

bool StreamDeck::deckConnected() const { return m_device && m_device->connected(); }

QString StreamDeck::error() const {
    if (auto *hid = qobject_cast<HidDeck *>(m_device.data()); hid && !hid->connected())
        return hid->problem();
    return {};
}

Deck::State StreamDeck::state() const {
    QJsonObject match = m_game->match();
    match["connected"] = m_game->ovr().value("connected").toBool();
    Deck::State st = Deck::State::from(m_game->channels(), match, m_game->session());
    for (const RcpClient::Track &t : m_rcp->tracks())
        st.titles.insert(t.clip, t.title);
    QStringList shown;
    for (const RcpGame::LaneAt &l : m_game->orderedLanes())
        if (!m_game->hiddenPads().contains(l.addr))
            shown << l.addr;
    st.shown = shown;
    st.position = [game = QPointer<RcpGame>(m_game)](const QString &addr) { return game ? game->position(addr) : 0; };
    st.mixLeft = [game = QPointer<RcpGame>(m_game)](const QString &addr) { return game ? game->left(addr) : std::nullopt; };
    return st;
}

Deck::View StreamDeck::view(const Deck::State &st) const {
    const QString m = model().isEmpty() ? QString("xl") : model();
    return {&st, rcpConnected(), m_game->duck(), m_settings->deckAnnounce() == "hold", layout(m)};
}

QString StreamDeck::model() const { return m_device && m_device->connected() ? m_device->model() : QString(); }

QVariantList StreamDeck::models() const {
    QVariantList out;
    for (const Deck::Model &m : Deck::models())
        out << QVariantMap{{"id", m.id}, {"name", m.name}, {"short", m.id == "mk2" ? QString("15 keys") : QString(m.name).remove("Stream Deck ")},
                           {"cols", m.cols}, {"rows", m.rows}, {"screens", m.px > 0}};
    return out;
}

QVariantList StreamDeck::functions() const {
    QVariantList out;
    for (const QString &f : Deck::Fns)
        out << QVariantMap{{"fn", f}, {"name", Deck::fnName(f)}};
    return out;
}

QStringList StreamDeck::layout(const QString &model) const { return Deck::layout(model, m_settings->deckLayout(model)); }

void StreamDeck::setKey(const QString &model, int key, const QString &fn) {
    QStringList l = layout(model);
    if (key < 0 || key >= l.size() || !Deck::Fns.contains(fn))
        return;
    l[key] = fn;
    m_settings->setDeckLayout(model, l == Deck::standard(model) ? QStringList() : l);
}

void StreamDeck::swapKeys(const QString &model, int a, int b) {
    QStringList l = layout(model);
    if (a < 0 || b < 0 || a >= l.size() || b >= l.size() || a == b)
        return;
    l.swapItemsAt(a, b);
    m_settings->setDeckLayout(model, l == Deck::standard(model) ? QStringList() : l);
}

void StreamDeck::resetLayout(const QString &model) { m_settings->setDeckLayout(model, {}); }

QJsonArray StreamDeck::facesJson() const {
    QJsonArray a;
    for (const Deck::Face &f : m_shown)
        a << f.json();
    return a;
}

void StreamDeck::draw() {
    if (!m_device)
        return;
    const Deck::State st = state();
    QList<Deck::Face> keys = Deck::faces(view(st));
    if (m_held >= 0) {
        // a hold in progress shows lit until it acts or is let go
        keys[m_held].lit = true;
        keys[m_held].sub = "Keep holding";
    }
    const QString skin = m_settings->deckSkin();
    const bool all = skin != m_shownSkin || m_shown.size() != keys.size();
    for (int k = 0; k < keys.size(); ++k)
        if (all || keys[k] != m_shown[k])
            m_device->setImage(k, Deck::image(keys[k], skin));
    m_shown = keys;
    m_shownSkin = skin;
}

void StreamDeck::tick() {
    if (const QString e = error(); e != m_lastError) {
        m_lastError = e;
        emit changed();
    }
    if (m_held >= 0 && m_heldSince.elapsed() >= HoldMs) {
        const int k = m_held;
        m_held = -1;
        const Deck::State st = state();
        if (const auto a = Deck::action(view(st), k); a && a->hold)
            send(a->commands);
    }
    draw();
}

void StreamDeck::key(int key, bool down) {
    const Deck::State st0 = state();
    const Deck::View v0 = view(st0);
    if (!m_device || key < 0 || key >= v0.layout().size())
        return;
    // the release goes by how the press was taken, whatever the setting says by then
    if (v0.fn(key) == "announce" && (m_announcing || m_settings->deckAnnounce() == "hold")) {
        down ? announceDown() : announceUp();
        draw();
        return;
    }
    const Deck::State st = state();
    const std::optional<Deck::Action> a = Deck::action(view(st), key);
    if (down && a && !a->hold) {
        send(a->commands);
    } else if (down && a && a->hold) {
        m_held = key;
        m_heldSince.start();
    } else if (!down && m_held == key) {
        qInfo("Stream Deck: key %d let go too soon: hold it for %d s", key, HoldMs / 1000);
        m_held = -1;
    }
    draw();
}

void StreamDeck::announceDown() {
    if (!rcpConnected())
        return;
    m_announcing = true;
    m_game->setAnnounceHeld(true);
    m_bringBack = false;
    send(RcpRules::duckCommands(m_game->channels(), qBound(0, m_game->duck(), 100), true));
}

void StreamDeck::announceUp() {
    if (!m_announcing)
        return;
    m_announcing = false;
    m_game->setAnnounceHeld(false);
    m_bringBack = true;
    ++m_release;
    m_unanswered = 0;
    bringBack();
}

void StreamDeck::bringBack() {
    if (!m_bringBack || m_unanswered > 0 || !rcpConnected())
        return;
    const QStringList commands = RcpRules::duckCommands(m_game->channels(), 100, false);
    m_unanswered = int(commands.size());
    for (const QString &c : commands)
        m_rcp->request(c, [this, self = QPointer<StreamDeck>(this), release = m_release](const RcpMessage &) {
            if (self && release == m_release && --m_unanswered == 0)
                m_bringBack = false;
        });
}

void StreamDeck::send(const QStringList &commands) {
    for (const QString &c : commands)
        m_rcp->request(c, [c](const RcpMessage &m) {
            // the server said no (a song plays during New game, OVR has the score, …): the keys show the state as
            // it is, so nothing else to do
            if (!m.ok())
                qWarning("Stream Deck: %s: %s", qPrintable(c), qPrintable(m.head));
        });
}
