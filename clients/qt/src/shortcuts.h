#pragma once
// The shortcuts of In-game (#351): buttons, each with what it does when it is pressed (one action or more) and a place on a grid
// of 6 × 3 cells. S is one cell, M two beside each other, L 2 × 2. When 18 cells are too few there is a fourth row.
// Kept in the game type's file as this app's own ("client": {"shortcuts": […]}), never the server's.
//
// Nothing covers another block or is outside the grid, and one with Stop now is always there: a list that is not so is mended.

#include <QJsonArray>
#include <QJsonObject>
#include <QList>
#include <QMap>
#include <QPoint>
#include <QRect>
#include <QString>
#include <QStringList>
#include <optional>

namespace Shortcuts {
constexpr int Cols = 6, Rows = 3, MostRows = 4;

/// One thing a press does: "play" (`arg` a lane, "1-60"), "run" (an automation's number), "announce" ("hold" or "toggle"),
/// "handover", "stop" (the music fades) or "stopnow".
struct Action {
    QString kind, arg;
    bool operator==(const Action &) const = default;
};

struct Shortcut {
    /// The lane's address for the one that came with a lane, "announce", "handover", "stop", "stopnow", or "s1", "s2"…
    QString id;
    /// Empty: those of the lane it plays, or of what it does.
    QString name, icon, color;
    char size = 'S';
    QPoint at;
    QList<Action> actions;

    QRect cells() const;
    /// The first lane it plays, whose cover and state it shows; empty when it plays none.
    QString lane() const;
    bool does(const QString &kind) const;
    bool operator==(const Shortcut &) const = default;
};
using List = QList<Shortcut>;

/// The icon of what an action does ("run", "announce", …), when the shortcut has none of its own.
QString iconOf(const QString &kind);

/// As In-game comes: a shortcut for each lane, in this order, then Announce, Hand over, Stop music and Stop now.
List standard(const QStringList &lanes);
/// From the top left, line by line, to compare two: the order of the list itself is that of F1 to F8 and the deck.
List inOrder(List l);
/// How many rows it needs: 3, or 4.
int rows(const List &l);
/// All inside the grid, none on another, no ID twice, and Stop now is there.
bool valid(const List &l);

/// With this size, the others moved aside when they must; nothing when there is no room.
std::optional<List> sized(const List &l, const QString &id, char size);
/// Dragged so that its corner is at the cell `to`: there when it is free, else in trade with the block that is there, when both
/// fit. Unchanged when neither works.
List moved(const List &l, const QString &id, QPoint to);
/// One more, in the first place there is; nothing when the grid is full.
std::optional<List> added(const List &l, Shortcut s);
/// An ID that no other has.
QString freeId(const List &l);
/// It can go, or change to these actions: not the last one that has Stop now without it.
bool mayRemove(const List &l, const QString &id);
bool mayDo(const List &l, const QString &id, const QList<Action> &actions);
/// Without it; unchanged when it may not go.
List removed(const List &l, const QString &id);

/// Without what is gone: an action whose lane is not among `lanes`, and a shortcut that then does nothing.
List without(const List &l, const QStringList &gone);
/// A lane has another address now.
List renamed(const List &l, const QString &from, const QString &to);

QJsonArray write(const List &l);
/// As it was kept. What is not understood is left out, blocks that do not fit are moved, and Stop now is put there.
List read(const QJsonArray &a);
/// The free places and sizes of #123, on their grid of 32 × 24, snapped to the nearest size and place.
List fromBefore(const QMap<QString, QRect> &blocks, const QStringList &lanes);
} // namespace Shortcuts
