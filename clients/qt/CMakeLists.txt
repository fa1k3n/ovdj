cmake_minimum_required(VERSION 3.24)
project(rinkdj-desktop VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.8 REQUIRED COMPONENTS Core Gui Network WebSockets Qml Quick QuickControls2 Test)
qt_standard_project_setup(REQUIRES 6.8)
# a qmldir in qml/ too, so the views there see the Rink singleton
qt_policy(SET QTP0004 NEW)

# Everything but QML and main(): the unit tests link it too.
qt_add_library(rinkdj_core STATIC
    src/engineclient.h src/engineclient.cpp
    src/settings.h src/settings.cpp
    src/util.h src/util.cpp
    src/images.h src/images.cpp
    src/automation.h src/automation.cpp
    src/spotifycatcher.h src/spotifycatcher.cpp
    src/rcpline.h src/rcpline.cpp
    src/rcpclient.h src/rcpclient.cpp
    src/rcplog.h src/rcplog.cpp
    src/rcpcompleter.h src/rcpcompleter.cpp
    src/rcprules.h src/rcprules.cpp
    src/keyedmodel.h src/keyedmodel.cpp
    src/rcpgame.h src/rcpgame.cpp
    src/rcpviews.h src/rcpviews.cpp
    src/rcpgametypes.h src/rcpgametypes.cpp
    src/rcpart.h src/rcpart.cpp
    src/deckhelper.h src/deckhelper.cpp)
target_include_directories(rinkdj_core PUBLIC src)
# Qt6::Test: the automation port sends keys with modifiers through QTest, so shortcuts see them (DC-15, DC-17)
target_link_libraries(rinkdj_core PUBLIC Qt6::Core Qt6::Gui Qt6::Network Qt6::WebSockets Qt6::Qml Qt6::Quick Qt6::Test)
qt_add_resources(rinkdj_core "data" PREFIX "/" FILES skins.json)
# the game types shipped with the app (#49): the web screen's, one source for both
qt_add_resources(rinkdj_core "gametypes" PREFIX "/gametypes" BASE ../rcp-web/gametypes FILES
    ../rcp-web/gametypes/index.json ../rcp-web/gametypes/standard.json
    ../rcp-web/gametypes/normal-match.json ../rcp-web/gametypes/f10-poolspel.json)
qt_add_resources(rinkdj_core "photos" PREFIX "/photos" BASE ../web/img/slots FILES
    ../web/img/slots/home.jpg ../web/img/slots/away.jpg ../web/img/slots/pause.jpg
    ../web/img/slots/pen.jpg ../web/img/slots/pp.jpg ../web/img/slots/int.jpg)

qt_add_executable(rinkdj-desktop src/main.cpp)
target_link_libraries(rinkdj-desktop PRIVATE rinkdj_core Qt6::QuickControls2)
target_compile_definitions(rinkdj-desktop PRIVATE PROJECT_VERSION_STRING="${PROJECT_VERSION}")
set_source_files_properties(qml/Rink.qml qml/RcpLook.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)
qt_add_qml_module(rinkdj-desktop
    URI RinkDJ
    VERSION 1.0
    QML_FILES
        qml/Main.qml qml/Rink.qml qml/Txt.qml qml/Btn.qml qml/Icon.qml qml/Cover.qml qml/Panel.qml
        qml/Toggle.qml qml/Field.qml qml/Scoreboard.qml qml/NowPlaying.qml qml/Pad.qml qml/Toast.qml
        qml/InGameView.qml qml/PlanningView.qml qml/TracksView.qml qml/DeckView.qml qml/SessionsView.qml qml/SettingsView.qml
        qml/RcpTerminal.qml
        qml/RcpLook.qml qml/RcpIcon.qml qml/rcpicons.js qml/RcpPress.qml qml/RcpCover.qml qml/RcpPad.qml qml/RcpPreset.qml
        qml/RcpScore.qml qml/RcpRing.qml qml/RcpSheetRow.qml qml/RcpSheet.qml qml/RcpInGame.qml
        qml/RcpScoreboard.qml qml/RcpPlanningView.qml qml/RcpTracksView.qml qml/RcpSessionsView.qml
        qml/RcpSettingsView.qml qml/GameTypePanel.qml qml/OvrGamePanel.qml qml/LaneChip.qml)
qt_add_resources(rinkdj-desktop "assets" PREFIX "/" BASE ../.. FILES ../../assets/rinkdj-64.png ../../assets/rinkdj-256.png)
qt_add_resources(rinkdj-desktop "fonts" PREFIX "/fonts" BASE fonts FILES fonts/Antonio.ttf)
# The RCP In-game screen's font (Barlow, SIL OFL) and the arena picture: the web screen's (clients/rcp-web, CREDITS.md)
qt_add_resources(rinkdj-desktop "rcplook" PREFIX "/rcp" BASE ../rcp-web FILES ../rcp-web/bg-arena.jpg
    ../rcp-web/fonts/Barlow-Regular.ttf ../rcp-web/fonts/Barlow-Medium.ttf ../rcp-web/fonts/Barlow-SemiBold.ttf ../rcp-web/fonts/Barlow-Bold.ttf)

install(TARGETS rinkdj-desktop RUNTIME DESTINATION bin)

include(CTest)
if(BUILD_TESTING)
    add_subdirectory(tests)
endif()
