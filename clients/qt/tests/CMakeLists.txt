# Unit tests (Qt Test). The Robot tests are in robot/ and run against the built client and the OVCP server.
foreach(t util images shortcuts settings skins automation spotifycatcher ovcpclient enginefinder ovcpcompleter ovcplog deckkeys deckrender streamdeck controller shuttle controls ovcprules keyedmodel ovcpgame ovcpviews ovcpadmin letin paireddevices gamecheck keepawake kitupdate kitnetwork kitlevel enginehealth ovcpautomation localplay landscape grip language)
    qt_add_executable(tst_${t} tst_${t}.cpp)
    target_link_libraries(tst_${t} PRIVATE ovdj_desktop_core Qt6::Test)
    target_compile_definitions(tst_${t} PRIVATE FIXTURES="${CMAKE_CURRENT_SOURCE_DIR}/fixtures" QML_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../qml")
    if(WIN32) # into a file as well: see packaging/windows/build.cmd
        set(results -o ${t}.results.txt,txt -o -,txt)
    endif()
    add_test(NAME ${t} COMMAND tst_${t} ${results})
    set_tests_properties(${t} PROPERTIES LABELS unit TIMEOUT 60 ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
endforeach()
# These wait for real greetings, beats and fades: 25 to 35 s on CI's Windows, and twice that when it is slow, where 60 s was not enough.
set_tests_properties(streamdeck ovcpviews ovcpgame kitupdate PROPERTIES TIMEOUT 180)

# The app itself: Main.qml loads whole, and so does every page. Two changes that are right alone can break this together
# (#257), and then nothing else here would show it but the Robot tests.
add_test(NAME desk-starts COMMAND ovdj-desktop --check)
set_tests_properties(desk-starts PROPERTIES LABELS unit TIMEOUT 60
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;QT_FORCE_STDERR_LOGGING=1;XDG_CONFIG_HOME=${CMAKE_CURRENT_BINARY_DIR}/desk-starts;OVDJ_PRESETS=${CMAKE_CURRENT_BINARY_DIR}/desk-starts/presets")

# Robot's scripts are for a Unix shell (#143): on Windows the unit tests only.
if(WIN32)
    return()
endif()

# The Robot tests, one ctest test a suite, so that they run at the same time (ctest -j): each suite has its own
# results folder and its own range of ports, so that two never take the same one. The first one builds Robot's venv.
add_test(NAME robot-venv COMMAND ${CMAKE_COMMAND} -E env ROBOT_SETUP_ONLY=1 ${CMAKE_CURRENT_SOURCE_DIR}/robot/run.sh)
set_tests_properties(robot-venv PROPERTIES LABELS robot TIMEOUT 300 FIXTURES_SETUP robot-venv)
# A stuck test, and a stuck run, end in time and leave nothing behind (#525).
add_test(NAME robot-guard COMMAND ${CMAKE_CURRENT_SOURCE_DIR}/robot/.venv/bin/python3 ${CMAKE_CURRENT_SOURCE_DIR}/robot/test_guard.py)
set_tests_properties(robot-guard PROPERTIES LABELS robot TIMEOUT 120 FIXTURES_REQUIRED robot-venv)
file(GLOB robot_suites RELATIVE ${CMAKE_CURRENT_SOURCE_DIR}/robot/suites ${CMAKE_CURRENT_SOURCE_DIR}/robot/suites/*.robot)
list(REMOVE_ITEM robot_suites __init__.robot)
list(SORT robot_suites)
# The run stops itself after ROBOT_LIMIT, with a log; ctest's own TIMEOUT is there if that fails.
# All below 32768: the ports from there up Linux gives to any connection, and one could be taken when a suite starts (#436).
set(port 12000)
foreach(file ${robot_suites})
    string(REPLACE ".robot" "" suite ${file})
    math(EXPR last "${port} + 349")
    if(last GREATER 32767)
        message(FATAL_ERROR "No ports left for ${suite}: give each suite fewer")
    endif()
    add_test(NAME robot-${suite} COMMAND ${CMAKE_CURRENT_SOURCE_DIR}/robot/run.sh
             --outputdir ${CMAKE_CURRENT_BINARY_DIR}/robot-results/${suite} --suite ${suite})
    set_tests_properties(robot-${suite} PROPERTIES LABELS robot TIMEOUT 600 FIXTURES_REQUIRED robot-venv
        ENVIRONMENT "ROBOT_LIMIT=540;OVDJ_DESKTOP=$<TARGET_FILE:ovdj-desktop>;OVDJ_PORTS=${port}-${last}")
    # The browser comes back from the Spotify sign in to one fixed port: the suites that log in take turns.
    file(STRINGS ${CMAKE_CURRENT_SOURCE_DIR}/robot/suites/${file} logs_in REGEX "spotify-login")
    if(logs_in)
        set_tests_properties(robot-${suite} PROPERTIES RESOURCE_LOCK spotify-login)
    endif()
    math(EXPR port "${port} + 350")
endforeach()
