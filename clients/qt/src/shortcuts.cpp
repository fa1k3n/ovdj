#include "shortcuts.h"

#include <QSet>
#include <algorithm>
#include <climits>

namespace Shortcuts {

static const QStringList Built{"announce", "handover", "stop", "stopnow"};

static QSize span(char size) { return size == 'L' ? QSize(2, 2) : size == 'M' ? QSize(2, 1) : QSize(1, 1); }

QString iconOf(const QString &kind) {
    return kind == "announce" ? "mic" : kind == "handover" ? "handover" : kind == "run" ? "automation" : kind == "stop" ? "stop" : kind == "stopnow" ? "cut" : "music";
}

QRect Shortcut::cells() const { return {at, span(size)}; }

QString Shortcut::lane() const {
    for (const Action &a : actions)
        if (a.kind == "play")
            return a.arg;
    return {};
}

bool Shortcut::does(const QString &kind) const {
    return std::any_of(actions.begin(), actions.end(), [&](const Action &a) { return a.kind == kind; });
}

static const Shortcut *find(const List &l, const QString &id) {
    const auto it = std::find_if(l.begin(), l.end(), [&](const Shortcut &s) { return s.id == id; });
    return it == l.end() ? nullptr : &*it;
}

static Shortcut built(const QString &kind, char size = 'S') {
    Shortcut s;
    s.id = kind;
    s.size = size;
    s.actions = {{kind, kind == "announce" ? QString("toggle") : QString()}};
    return s;
}

static bool isFree(const List &l, const QRect &r, int rows) {
    return QRect(0, 0, Cols, rows).contains(r) && std::none_of(l.begin(), l.end(), [&](const Shortcut &s) { return s.cells().intersects(r); });
}

/// The free place for a block of this size that is nearest to `want`; the first one, row by row, when several are as near.
static std::optional<QPoint> nearest(const List &l, char size, QPoint want, int rows) {
    std::optional<QPoint> best;
    int far = INT_MAX;
    for (int y = 0; y < rows; ++y)
        for (int x = 0; x < Cols; ++x) {
            const int d = (x - want.x()) * (x - want.x()) + (y - want.y()) * (y - want.y());
            if (d < far && isFree(l, {QPoint(x, y), span(size)}, rows))
                best = QPoint(x, y), far = d;
        }
    return best;
}

/// `fixed` where they are, and `rest` as near to where they want to be as there is room, the largest first. In the order of `as`.
static std::optional<List> settle(const List &fixed, List rest, int rows, const List &as) {
    std::stable_sort(rest.begin(), rest.end(), [](const Shortcut &a, const Shortcut &b) {
        return span(a.size).width() * span(a.size).height() > span(b.size).width() * span(b.size).height();
    });
    List out = fixed;
    for (Shortcut s : rest) {
        const auto p = nearest(out, s.size, s.at, rows);
        if (!p)
            return {};
        s.at = *p;
        out << s;
    }
    List ordered;
    for (const Shortcut &s : as)
        if (const Shortcut *is = find(out, s.id))
            ordered << *is;
    return ordered;
}

int rows(const List &l) {
    int n = Rows;
    for (const Shortcut &s : l)
        n = std::max(n, s.cells().bottom() + 1);
    return n;
}

bool valid(const List &l) {
    QSet<QString> ids;
    List before;
    bool now = false;
    for (const Shortcut &s : l) {
        if (s.id.isEmpty() || ids.contains(s.id) || s.actions.isEmpty() || !isFree(before, s.cells(), MostRows))
            return false;
        ids << s.id;
        before << s;
        now = now || s.does("stopnow");
    }
    return now;
}

List inOrder(List l) {
    std::sort(l.begin(), l.end(), [](const Shortcut &a, const Shortcut &b) { return std::pair(a.at.y(), a.at.x()) < std::pair(b.at.y(), b.at.x()); });
    return l;
}

List standard(const QStringList &lanes) {
    const qsizetype n = lanes.size();
    // beside Announce as an L there are 4 + 4 cells, and 3 beside the other buttons; a fourth row has 6 more
    const int high = n <= 11 ? Rows : MostRows;
    const char ann = n <= 17 ? 'L' : n <= 19 ? 'M' : 'S';
    List l;
    const auto put = [&](Shortcut s, QPoint at) {
        s.at = at;
        l << s;
    };
    put(built("announce", ann), {ann == 'S' ? 5 : 4, 0});
    put(built("handover"), {3, high - 1});
    put(built("stop"), {4, high - 1});
    put(built("stopnow"), {5, high - 1});
    List of;
    for (qsizetype i = 0; i < n; ++i) {
        Shortcut s;
        s.id = lanes[i];
        s.actions = {{"play", lanes[i]}};
        // the first two are wide, under each other, as long as there is room for all
        s.size = (i == 0 && n <= 10) || (i == 1 && n <= 9) ? 'M' : 'S';
        std::optional<QPoint> first;
        if (i == 1 && s.size == 'M')
            first = QPoint(0, 1);
        for (int y = 0; y < high && !first; ++y)
            for (int x = 0; x < Cols && !first; ++x)
                if (isFree(l, {QPoint(x, y), span(s.size)}, high))
                    first = QPoint(x, y);
        if (!first)
            break; // more lanes than the grid has cells: they are in the Set list, without a shortcut
        s.at = *first;
        l << s;
        of << s;
    }
    return of + l.first(4);
}

std::optional<List> sized(const List &l, const QString &id, char size) {
    const Shortcut *is = find(l, id);
    if (!is || !QString("SML").contains(size))
        return {};
    Shortcut s = *is;
    s.size = size;
    for (int high = rows(l); high <= MostRows; ++high) {
        s.at = {std::min(is->at.x(), Cols - span(size).width()), std::min(is->at.y(), high - span(size).height())};
        List fixed{s}, rest;
        for (const Shortcut &o : l)
            if (o.id != id)
                (o.cells().intersects(s.cells()) ? rest : fixed) << o;
        if (const auto out = settle(fixed, rest, high, l))
            return out;
        // no room so: all but this one may move
        rest = l;
        rest.removeIf([&](const Shortcut &o) { return o.id == id; });
        if (const auto out = settle({s}, rest, high, l))
            return out;
    }
    return {};
}

List moved(const List &l, const QString &id, QPoint to) {
    const Shortcut *is = find(l, id);
    if (!is)
        return l;
    const int high = rows(l);
    const QSize z = span(is->size);
    const QPoint at(std::clamp(to.x(), 0, Cols - z.width()), std::clamp(to.y(), 0, high - z.height()));
    List others = l;
    others.removeIf([&](const Shortcut &o) { return o.id == id; });
    const auto with = [&](const QMap<QString, QPoint> &places) {
        List out = l;
        for (Shortcut &s : out)
            if (places.contains(s.id))
                s.at = places[s.id];
        return out;
    };
    if (isFree(others, {at, z}, high))
        return with({{id, at}});
    // in trade: with the one under it
    for (const Shortcut &o : others) {
        if (!o.cells().contains(at))
            continue;
        const List out = with({{id, o.at}, {o.id, is->at}});
        return valid(out) && rows(out) <= high ? out : l;
    }
    return l;
}

std::optional<List> added(const List &l, Shortcut s) {
    for (int high = rows(l); high <= MostRows; ++high)
        for (int y = 0; y < high; ++y)
            for (int x = 0; x < Cols; ++x)
                if (isFree(l, {QPoint(x, y), span(s.size)}, high)) {
                    s.at = {x, y};
                    return l + List{s};
                }
    return {};
}

QString freeId(const List &l) {
    int n = 1;
    while (find(l, QString("s%1").arg(n)))
        ++n;
    return QString("s%1").arg(n);
}

static bool stopElsewhere(const List &l, const QString &id) {
    return std::any_of(l.begin(), l.end(), [&](const Shortcut &s) { return s.id != id && s.does("stopnow"); });
}

bool mayRemove(const List &l, const QString &id) { return find(l, id) && stopElsewhere(l, id); }

bool mayDo(const List &l, const QString &id, const QList<Action> &actions) {
    return !actions.isEmpty() && (stopElsewhere(l, id) || std::any_of(actions.begin(), actions.end(), [](const Action &a) { return a.kind == "stopnow"; }));
}

List removed(const List &l, const QString &id) {
    if (!mayRemove(l, id))
        return l;
    List out = l;
    out.removeIf([&](const Shortcut &s) { return s.id == id; });
    return out;
}

List without(const List &l, const QStringList &gone) {
    List out;
    for (Shortcut s : l) {
        s.actions.removeIf([&](const Action &a) { return a.kind == "play" && gone.contains(a.arg); });
        if (!s.actions.isEmpty())
            out << s;
    }
    return out;
}

List renamed(const List &l, const QString &from, const QString &to) {
    List out = l;
    for (Shortcut &s : out) {
        if (s.id == from && !find(l, to))
            s.id = to;
        for (Action &a : s.actions)
            if (a.kind == "play" && a.arg == from)
                a.arg = to;
    }
    return out;
}

QJsonArray write(const List &l) {
    QJsonArray a;
    for (const Shortcut &s : l) {
        QJsonArray does;
        for (const Action &x : s.actions)
            does << (x.arg.isEmpty() ? QJsonObject{{"do", x.kind}} : QJsonObject{{"do", x.kind}, {"with", x.arg}});
        QJsonObject o{{"id", s.id}, {"size", QString(QChar(s.size))}, {"at", QJsonArray{s.at.x(), s.at.y()}}, {"actions", does}};
        for (const auto &[k, v] : {std::pair{"name", s.name}, {"icon", s.icon}, {"color", s.color}})
            if (!v.isEmpty())
                o[k] = v;
        a << o;
    }
    return a;
}

/// Everything with a place of its own: first as they are, then moved, then with a fourth row, then made smaller, the last ones
/// first. What still finds no room is left out, never one with Stop now.
static List mended(List l) {
    if (std::none_of(l.begin(), l.end(), [](const Shortcut &s) { return s.does("stopnow"); })) {
        l.removeIf([](const Shortcut &s) { return s.id == "stopnow"; });
        Shortcut s = built("stopnow");
        s.at = {Cols - 1, Rows - 1};
        l << s;
    }
    if (valid(l))
        return l;
    for (;;) {
        for (int high = Rows; high <= MostRows; ++high) {
            List fixed, rest;
            for (const Shortcut &s : std::as_const(l))
                (isFree(fixed, s.cells(), high) ? fixed : rest) << s;
            if (const auto out = settle(fixed, rest, high, l))
                return *out;
            if (const auto out = settle({}, l, high, l))
                return *out;
        }
        auto big = std::find_if(l.rbegin(), l.rend(), [](const Shortcut &s) { return s.size != 'S'; });
        if (big != l.rend()) {
            big->size = big->size == 'L' ? 'M' : 'S';
            continue;
        }
        const auto last = std::find_if(l.rbegin(), l.rend(), [&](const Shortcut &s) { return !s.does("stopnow") || stopElsewhere(l, s.id); });
        if (last == l.rend())
            return l;
        l.erase(std::next(last).base());
    }
}

List read(const QJsonArray &a) {
    static const QStringList kinds = QStringList{"play", "run"} + Built;
    List l;
    for (const QJsonValue &v : a) {
        const QJsonObject o = v.toObject();
        Shortcut s;
        s.id = o["id"].toString();
        s.name = o["name"].toString(), s.icon = o["icon"].toString(), s.color = o["color"].toString();
        const QString z = o["size"].toString();
        s.size = z == "L" ? 'L' : z == "M" ? 'M' : 'S';
        const QJsonArray at = o["at"].toArray();
        s.at = {std::clamp(at.at(0).toInt(), 0, Cols - 1), std::clamp(at.at(1).toInt(), 0, MostRows - 1)};
        for (const QJsonValue &d : o["actions"].toArray()) {
            Action x{d["do"].toString(), d["with"].toString()};
            if (!kinds.contains(x.kind) || ((x.kind == "play" || x.kind == "run") && x.arg.isEmpty()))
                continue;
            if (x.kind == "announce" && x.arg != "hold")
                x.arg = "toggle";
            s.actions << x;
        }
        if (!s.id.isEmpty() && !s.actions.isEmpty() && !find(l, s.id))
            l << s;
    }
    return mended(l);
}

List fromBefore(const QMap<QString, QRect> &blocks, const QStringList &lanes) {
    if (blocks.isEmpty())
        return standard(lanes);
    List l;
    const auto take = [&](Shortcut s) {
        if (const QRect r = blocks.value(s.id); r.isValid()) {
            // a cell was 5⅓ × 8 of theirs
            const bool wide = r.width() >= 8, tall = r.height() >= 12;
            s.size = wide && tall ? 'L' : wide ? 'M' : 'S';
            s.at = {std::clamp(qRound(r.x() * Cols / 32.), 0, Cols - 1), std::clamp(qRound(r.y() * Rows / 24.), 0, Rows - 1)};
        }
        l << s;
    };
    for (const QString &lane : lanes) {
        Shortcut s;
        s.id = lane;
        s.actions = {{"play", lane}};
        take(s);
    }
    for (const QString &b : Built)
        take(built(b));
    return mended(l);
}
} // namespace Shortcuts
