*** Settings ***
Documentation     Setup › Admin (#232): the list of what was played, the check of it and a private session, only on an admin's screen.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Songs That Were Played Are Listed By Game
    [Tags]    DC-100    DC-101
    Go To Setup    admin
    Text Should Contain    admin-none    No songs have been played yet
    Other Client Sends    MATCH SET HOMENAME "Norrvik" AWAYNAME "Hamnstad"
    Other Client Sends    PLAY 1-60 goals/rock-the-rink
    Text Should Contain    admin-private-hint    Stop the music
    Other Client Sends    STOP 1-60 MIX 0
    Go To Setup    server
    Go To Setup    admin
    Text Should Contain    admin-game-0    Norrvik – Hamnstad
    Text Should Contain    admin-game-0    1 song
    Item Property Should Be    admin-game-0    checked    true
    Click    admin-days
    Should Be Visible    admin-from
    Type Into    admin-to    31 Dec
    Should Be Visible    admin-days-wrong
    Click    admin-game-0
    Should Not Be Visible    admin-from

The List Is Checked
    [Tags]    DC-101
    Click    admin-verify
    Text Should Contain    admin-checked    Nothing was changed
    Take Screenshot    admin

A Private Session Is Seen On The Tab
    [Tags]    DC-101
    Click    toggle-private
    Text Should Contain    toggle-private    Private
    Should Be Visible    setup-wrong-admin
    Take Screenshot    admin-private
    Other Client Sends    PLAY 1-60 goals/rock-the-rink
    Other Client Sends    STOP 1-60 MIX 0
    Click    toggle-private
    Text Should Contain    toggle-private    Songs are written down
    Should Not Be Visible    setup-wrong-admin
    Go To Setup    server
    Go To Setup    admin
    Text Should Contain    admin-game-0    1 song

Another Computer Sees It Only When It Is Made An Admin
    [Tags]    DC-100
    Restart OVCP Server As Another Computer
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Text Should Be    server-status    Connected to ${there}
    Should Not Be Visible    setup-tab-admin
