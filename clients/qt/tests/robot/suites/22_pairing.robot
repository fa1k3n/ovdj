*** Settings ***
Documentation     A server on another computer (#208): the desktop app asks for its PIN once, and is known from then on. The server
...               listens on this computer's own address on the network, where it takes the app for another computer's.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
The PIN Pairs This Computer Once
    [Tags]    DC-92
    Restart OVCP Server As Another Computer
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    Text Should Contain    server-status    does not know this computer yet
    Should Be Visible    setup-wrong-server
    Text Should Contain    offline-text    pair it in Setup
    Take Screenshot    pair-asks
    # In-game says it too, and leads here
    Go To    in-game
    Text Should Contain    ovcp-offline    not paired
    Text Should Be    ovcp-conn    Not paired
    Take Screenshot    pair-ingame
    Click    ovcp-offline
    Should Be Visible    pair-pin
    Type Into    pair-pin    000000
    Click    pair-go
    Text Should Contain    pair-error    Wrong PIN
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Text Should Be    server-status    Connected to ${there}
    Should Not Be Visible    offline-banner
    Should Not Be Visible    pair-pin
    # it may do everything
    Go To    in-game
    Click    ovcp-announce
    OVCP Log Should Contain    DUCK
    # known at the next start of the app
    Stop Client
    Start Client    --ovcp-terminal
    Text Should Be    ovcp-conn    Connected
    OVCP Log Should Contain    TOKEN …

The PIN For Another Screen
    [Tags]    DC-93
    Go To Setup    server
    Click    pair-show
    ${pin}=    The Servers PIN
    Text Should Be    pair-shown    ${pin}
    Take Screenshot    pair-another
    Click    pair-show
    Should Not Be Visible    pair-shown

A Server That Has Forgotten It Asks Again
    [Tags]    DC-92
    Go To Setup    server
    Click    pair-forget
    Should Be Visible    pair-pin
    Text Should Contain    server-status    does not know this computer yet
