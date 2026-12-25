*** Settings ***
Documentation     The splash at start (#131, #348): the puck, the skate and the ball that become a record, the credits, and what the app waits for. Its
...               client is started with --splash, as tests otherwise start without it.
Resource          ../resources/common.resource
Test Teardown     Run Keywords    Screenshot If Failed    AND    Stop Everything

*** Test Cases ***
The Splash Shows The Credits And Goes When The Server Is Read
    [Tags]    DC-70
    Start OVCP Server
    Start Client    --splash
    Should Be Visible    splash
    Text Should Contain    splash-step    ${PRODUCT} Desktop
    # the credits stand from the first second, while the things still go round the record (#348)
    Item Property Should Be    splash-credits    opacity    1    timeout=2s
    Take Screenshot    splash-round    item=splash
    # in a window of its own, with the desktop behind it; the app's window waits (#167)
    Item Property Should Be    splash    clear    true
    Should Not Be Visible    ovcp-ingame
    # it stays at least as long as its animation, then goes once the app has read the server
    Sleep    3.3s
    Item Property Should Be    splash    t    3.8    timeout=2s
    Take Screenshot    splash-name    item=splash
    Should Be Visible    splash    # the credits can be read (#236)
    Should Not Be Visible    ovcp-ingame
    Should Not Be Visible    splash    timeout=6s
    Should Be Visible    ovcp-ingame

Without A Server It Says So, And The App Opens Anyway
    [Tags]    DC-70
    Start OVCP Server
    Stop OVCP Server
    Start Client    --splash
    Text Should Contain    splash-step    Connecting to 127.0.0.1    timeout=4s
    Should Be Visible    splash
    # at most about 8 s: then the app opens with its banner and keeps trying
    Should Not Be Visible    splash    timeout=10s
    Should Be Visible    ovcp-ingame

A Key Skips It
    [Tags]    DC-70
    Start OVCP Server
    Start Client    --splash
    Should Be Visible    splash
    Press Key    Escape    item=splash
    Should Not Be Visible    splash    timeout=2s
    Should Be Visible    ovcp-ingame
