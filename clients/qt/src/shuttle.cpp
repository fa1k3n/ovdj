#include "shuttle.h"

#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcprules.h"
#include "settings.h"

#include <algorithm>
#include <cmath>
#include <iterator>
#include <utility>

namespace {
struct Fn {
    const char *fn, *name;
    int button; // from the start
};
// Beside the wheel are 14 and 15, under it 10 and 11, and below them 12 and 13; 1 to 4 and 5 to 9 are the rows at the top.
const Fn Fixed[] = {
    {"play", QT_TRANSLATE_NOOP("Shuttle", "Play and stop, as Space"), 12},
    {"in", QT_TRANSLATE_NOOP("Shuttle", "Set In in Media"), 10},
    {"out", QT_TRANSLATE_NOOP("Shuttle", "Set Out in Media"), 11},
    {"prev", QT_TRANSLATE_NOOP("Shuttle", "The song before"), 14},
    {"next", QT_TRANSLATE_NOOP("Shuttle", "The next song"), 15},
    {"announce", QT_TRANSLATE_NOOP("Shuttle", "Announce"), 1},
    {"then", QT_TRANSLATE_NOOP("Shuttle", "Hand over"), 4},
    {"stop", QT_TRANSLATE_NOOP("Shuttle", "Stop music"), 13},
};
bool known(const QString &fn) {
    return (fn.startsWith("pad:") && fn.size() > 4) || std::any_of(std::begin(Fixed), std::end(Fixed), [&](const Fn &f) { return fn == f.fn; });
}
/// Longer than any song: it plays on until it is stopped, also past its end point.
constexpr qint64 OnAndOn = 24 * 3600 * 1000;
} // namespace

Shuttle::Shuttle(OvcpGame *game, Settings *settings, QObject *parent)
    : QObject(parent), m_game(game), m_settings(settings), m_factory(&ShuttleDevice::make), m_buttons(cleaned(settings->shuttleButtons().value_or(defaults()))),
      m_announce(game, settings) {
    connect(m_game, &OvcpGame::changed, this, [this] {
        m_announce.bringBack();
        if (!m_game->up()) { // what was asked for is never answered
            m_asking = false;
            m_next.reset();
            m_flows.clear();
        }
        emit changed();
    });
    m_jog.setSingleShot(true);
    m_jog.setInterval(JogMs);
    connect(&m_jog, &QTimer::timeout, this, &Shuttle::tellJog);
    m_rest.setSingleShot(true);
    m_rest.setInterval(RestMs);
    connect(&m_rest, &QTimer::timeout, this, &Shuttle::rested);
    m_roll.setInterval(RollMs);
    m_roll.setTimerType(Qt::PreciseTimer);
    connect(&m_roll, &QTimer::timeout, this, [this] { emit rolled(speed(m_position) * m_since.restart() / 1000.0); });
}

Shuttle::~Shuttle() { setEnabled(false); }

void Shuttle::setEnabled(bool on) {
    if (on == enabled())
        return;
    if (on) {
        m_device = m_factory();
        m_device->setParent(this);
        connect(m_device, &ShuttleDevice::report, this, &Shuttle::take);
        connect(m_device, &ShuttleDevice::connectedChanged, this, [this] {
            if (!plugged())
                letGo();
            emit changed();
        });
    } else {
        letGo();
        delete m_device;
        m_learning.clear();
        m_last.clear();
    }
    emit changed();
}

/// Pulled out or switched off: nothing is held or turned any more.
void Shuttle::letGo() {
    m_state.forget();
    m_announce.press(false);
    turn(0);
}

// ---------- what its buttons do ----------

QJsonObject Shuttle::defaults() {
    QJsonObject o;
    for (const Fn &f : Fixed)
        o[f.fn] = f.button;
    return o;
}

QJsonObject Shuttle::cleaned(const QJsonObject &from) {
    QJsonObject out;
    QList<int> used;
    for (auto it = from.begin(); it != from.end(); ++it) {
        const int b = it->toInt(-1);
        // a shortcut may still be without one
        if (!known(it.key()) || b < 0 || b > ShuttleState::Buttons || (b == 0 && !it.key().startsWith("pad:")) || (b > 0 && used.contains(b)))
            continue;
        out[it.key()] = b;
        used << b;
    }
    return out;
}

void Shuttle::keep(const QJsonObject &buttons) {
    m_buttons = buttons;
    m_settings->setShuttleButtons(buttons);
    emit changed();
}

void Shuttle::learn(const QString &fn) {
    if (!fn.isEmpty() && (!known(fn) || !enabled()))
        return;
    m_learning = fn;
    if (fn.startsWith("pad:") && !m_buttons.contains(fn)) {
        QJsonObject b = m_buttons;
        b[fn] = 0;
        return keep(b);
    }
    emit changed();
}

void Shuttle::clear(const QString &fn) {
    QJsonObject b = m_buttons;
    b.remove(fn);
    if (m_learning == fn)
        m_learning.clear();
    keep(b);
}

void Shuttle::reset() {
    m_learning.clear();
    keep(defaults());
}

QString Shuttle::functionOf(int button) const {
    for (auto it = m_buttons.begin(); it != m_buttons.end(); ++it)
        if (it->toInt() == button)
            return it.key();
    return {};
}

QVariantList Shuttle::rows() const {
    QVariantList all;
    const auto add = [&](const QString &fn, const QString &group, const QString &name) {
        all << QVariantMap{{"fn", fn}, {"group", group}, {"name", name}, {"button", m_buttons[fn].toInt()}};
    };
    for (const Fn &f : Fixed)
        add(f.fn, {}, tr(f.name));
    for (auto it = m_buttons.begin(); it != m_buttons.end(); ++it)
        if (it.key().startsWith("pad:"))
            add(it.key(), tr("Shortcuts"), it.key().mid(4));
    return all;
}

QStringList Shuttle::lanes() const {
    QStringList all;
    for (int i = 0; i < m_game->pads()->count(); ++i)
        if (const QString n = m_game->pads()->get(i).value("name").toString(); !all.contains(n))
            all << n;
    return all;
}

QString Shuttle::laneNamed(const QString &name) const {
    for (int i = 0; i < m_game->pads()->count(); ++i)
        if (const QVariantMap p = m_game->pads()->get(i); p.value("name").toString() == name)
            return p.value("addr").toString();
    return {};
}

// ---------- what comes from it ----------

void Shuttle::say(const QString &text) {
    if (text == m_last)
        return;
    m_last = text;
    emit lastChanged();
}

void Shuttle::take(const QByteArray &report) {
    const ShuttleState::Change c = m_state.take(report);
    if (c.shuttle != m_position) {
        turn(c.shuttle);
        say(tr("Ring: %1").arg(c.shuttle));
    }
    // a hand on the ring moves the wheel a little too
    if (c.jog && m_position == 0) {
        say(c.jog > 0 ? tr("Wheel: forwards") : tr("Wheel: backwards"));
        m_steps += c.jog;
        m_rest.start();
        if (!m_jog.isActive()) // the first step at once
            tellJog();
    }
    // the wheel's steps before a button are for what was there before it: "next" must not take them to the next song
    if (!c.down.isEmpty())
        tellJog();
    for (int b : c.up)
        press(b, false);
    for (int b : c.down)
        press(b, true);
}

void Shuttle::tellJog() {
    if (const int n = std::exchange(m_steps, 0)) {
        m_jog.start();
        emit jogged(n);
    }
}

double Shuttle::speed(int position) {
    static constexpr double By[] = {0, .25, .5, 1, 2, 4, 8, 16};
    const double s = By[std::min(std::abs(position), ShuttleState::Most)];
    return position < 0 ? -s : s;
}

void Shuttle::turn(int position) {
    if (position == m_position)
        return;
    // how far it came at the speed it had
    if (m_position != 0 && m_since.isValid())
        emit rolled(speed(m_position) * m_since.restart() / 1000.0);
    const bool begins = m_position == 0;
    m_position = position;
    if (position == 0) {
        m_roll.stop();
        m_since.invalidate();
        silence();
    } else if (!m_roll.isActive()) {
        m_since.start();
        m_roll.start();
    }
    if (speed(position) != 1 && !m_flows.isEmpty())
        silence();
    emit positionChanged();
    if (begins) // heard at once, from where the line is
        emit rolled(0);
}

void Shuttle::press(int button, bool down) {
    const QString fn = functionOf(button);
    if (down)
        say(tr("Button %1").arg(button));
    if (down && !m_learning.isEmpty()) {
        QJsonObject b = m_buttons;
        if (!fn.isEmpty() && fn != m_learning)
            fn.startsWith("pad:") ? void(b[fn] = 0) : b.remove(fn);
        b[std::exchange(m_learning, {})] = button;
        return keep(b);
    }
    if (fn == "announce")
        return m_announce.press(down);
    if (!down || fn.isEmpty() || !m_game->up())
        return;
    if (fn == "stop")
        return m_game->stopMusic();
    if (fn == "then") {
        for (int i = 0; i < m_game->pads()->count(); ++i)
            if (const QString addr = m_game->pads()->get(i).value("addr").toString(); m_game->canHandOver(addr))
                return m_game->handOverFrom(addr);
        return emit toast(tr("Nothing plays that has a lane to hand over to"));
    }
    if (fn.startsWith("pad:")) {
        const QString addr = laneNamed(fn.mid(4));
        return addr.isEmpty() ? emit toast(tr("There is no shortcut %1 now").arg(fn.mid(4))) : m_game->tapPad(addr);
    }
    emit pressed(fn);
}

// ---------- what is heard ----------

void Shuttle::hear(const QString &clip, double sec, const QString &lane) {
    // from Spotify the pieces would come too late, and each is a play there: its line moves, unheard
    if (clip.isEmpty() || clip.startsWith("spotify:"))
        return;
    const bool plain = speed(m_position) == 1;
    if (plain && m_flows == clip)
        return; // it plays on, as it is
    if (m_asking) {
        m_next = Piece{clip, lane, qRound64(sec * 1000)};
        return;
    }
    const bool heard = m_game->hearPiece(clip, qRound64(sec * 1000), plain ? OnAndOn : PieceMs, lane, [self = QPointer<Shuttle>(this)](const OvcpMessage &m) {
        if (!self)
            return;
        self->m_asking = false;
        if (m.ok()) {
            self->m_told = false;
        } else {
            self->m_flows.clear();
            if (!std::exchange(self->m_told, true))
                emit self->toast(m.code == 503   ? tr("This screen may not do that (pair it with the server)")
                                 : m.code == 404 ? tr("Headphones: that song is not in the music folder")
                                                 : tr("Headphones: %1").arg(OvcpRules::refusalReason(m.head).isEmpty() ? m.head : OvcpRules::refusalReason(m.head)));
        }
        if (const auto p = std::exchange(self->m_next, {}))
            self->hear(p->clip, p->ms / 1000.0, p->lane);
    });
    if (heard) {
        m_asking = true;
        m_flows = plain ? clip : QString();
    } else if (m_game->up() && !std::exchange(m_told, true)) {
        emit toast(tr("The wheel is heard in the headphones, and nobody has them on: see Setup › Sound"));
    }
}

/// What plays on by itself stops. The short pieces end by themselves.
void Shuttle::silence() {
    m_next.reset();
    if (!std::exchange(m_flows, {}).isEmpty())
        m_game->stopPiece();
}
