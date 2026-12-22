*** Settings ***
Documentation     The splash at start (#131): the puck that becomes a record, the credits, and what the app waits for. Its
...               client is started with --splash, as tests otherwise start without it.
Resource          ../resources/common.resource
Test Teardown     Run Keywords    Screenshot If Failed    AND    Stop Everything

*** Test Cases ***
The Splash Shows The Credits And Goes When The Server Is Read
    [Tags]    DC-70
    Start RCP Server
    Start Client    --splash
    Should Be Visible    splash
    Text Should Contain    splash-step    Puckspin
    # it stays at least as long as its animation, then goes once the app has read the server
    Sleep    1s
    Should Be Visible    splash
    Should Not Be Visible    splash    timeout=6s
    Should Be Visible    rcp-ingame

Without A Server It Says So, And The App Opens Anyway
    [Tags]    DC-70
    Start RCP Server
    Stop RCP Server
    Start Client    --splash
    Text Should Contain    splash-step    Connecting to 127.0.0.1    timeout=4s
    Should Be Visible    splash
    # at most about 8 s: then the app opens with its banner and keeps trying
    Should Not Be Visible    splash    timeout=10s

A Key Skips It
    [Tags]    DC-70
    Start RCP Server
    Start Client    --splash
    Should Be Visible    splash
    Press Key    Escape    item=splash
    Should Not Be Visible    splash    timeout=2s
