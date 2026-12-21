# Unit tests (Qt Test). The Robot tests are in robot/ and run against the built client and the RCP server.
foreach(t util images settings skins automation spotifycatcher rcpclient rcpcompleter rcplog deckkeys deckrender streamdeck rcprules keyedmodel rcpgame rcpviews landscape)
    qt_add_executable(tst_${t} tst_${t}.cpp)
    target_link_libraries(tst_${t} PRIVATE rinkdj_core Qt6::Test)
    target_compile_definitions(tst_${t} PRIVATE FIXTURES="${CMAKE_CURRENT_SOURCE_DIR}/fixtures" QML_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../qml")
    add_test(NAME ${t} COMMAND tst_${t})
    set_tests_properties(${t} PROPERTIES LABELS unit TIMEOUT 60 ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
endforeach()

add_test(NAME robot COMMAND ${CMAKE_CURRENT_SOURCE_DIR}/robot/run.sh --outputdir ${CMAKE_CURRENT_BINARY_DIR}/robot-results)
set_tests_properties(robot PROPERTIES LABELS robot TIMEOUT 900
    ENVIRONMENT "RINKDJ_DESKTOP=$<TARGET_FILE:rinkdj-desktop>")
