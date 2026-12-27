#pragma once
// The names people see (#254): `Names` in QML. They are written once, in clients/ovcp-web/names.js, and CMake reads them.
// Programs, folders and services do not use them, and stay when they change.

#include <QObject>
#include <QString>

class Names : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString product READ product CONSTANT)
    Q_PROPERTY(QString longName READ longName CONSTANT)
    Q_PROPERTY(QString desktop READ desktop CONSTANT)
    Q_PROPERTY(QString engine READ engine CONSTANT)
    Q_PROPERTY(QString protocol READ protocol CONSTANT)
public:
    using QObject::QObject;
    static QString product() { return QStringLiteral(OVDJ_PRODUCT); }
    static QString longName() { return QStringLiteral(OVDJ_LONG_NAME); }
    static QString desktop() { return QStringLiteral(OVDJ_PRODUCT " Desktop"); }
    // what plays the music: never "the box" or "the server" to a person (#528)
    static QString engine() { return QStringLiteral(OVDJ_PRODUCT " Engine"); }
    static QString protocol() { return QStringLiteral(OVDJ_PROTOCOL); }
};
