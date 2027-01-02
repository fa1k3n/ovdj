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

The Tab Is Still There After Engine Was Away
    [Documentation]    #974: Admin asks Engine when the tab opens, and not in the middle of working out the tabs: the log has no binding loop.
    [Tags]    DC-100
    Go To Setup    admin
    Stop OVCP Server
    Client Should Be Disconnected
    Start OVCP Server
    Client Should Be Connected    20s
    Should Be Visible    setup-tab-admin
    Should Be Visible    admin-save

A Song Gets A Sponsor In Media And Is In The Sponsor Report
    [Tags]    DC-139    DC-140    RP-175    RP-176
    Should Be Visible    admin-no-sponsor
    Go To    tracks
    Click    media-song-0
    Type Into    media-sponsor    The Ice Bakery
    Press Key    Return
    OVCP Log Should Contain    → SPONSOR goals/away-horn "The Ice Bakery"
    Item Property Should Be    media-sponsor    text    The Ice Bakery
    Take Screenshot    media-sponsor
    Click    media-song-1
    # written with other capitals it is the same sponsor
    Type Into    media-sponsor    the ice bakery
    Press Key    Return
    OVCP Log Should Contain    → SPONSOR sfx/make-some-noise "The Ice Bakery"
    Other Client Sends    PLAY 1-50 goals/away-horn
    Sleep    1.2s
    Other Client Sends    STOP 1-50 MIX 0
    Go To Setup    admin
    Text Should Be    admin-sponsor-0    The Ice Bakery · 1 time
    Should Not Be Visible    admin-no-sponsor
    Should Not Be Visible    admin-sponsor-each
    Should Be Visible    admin-save-sponsor
    Take Screenshot    admin-sponsor

Each Save Button Opens Its Dialog And Saves
    [Documentation]    #431: they did nothing, and no test pressed them.
    [Tags]    DC-101    DC-140
    Click    admin-save
    ${all}=    Save Through Dialog    admin-save-dialog    Save the songs that were played    .csv
    Should Contain    ${all}    Rock the Rink
    Click    admin-save-text
    ${text}=    Save Through Dialog    admin-save-dialog    Save the songs that were played    .txt
    Should Contain    ${text}    Rock the Rink
    Click    admin-save-sponsor
    ${sponsor}=    Save Through Dialog    admin-save-dialog    Save the sponsor report    .csv
    Should Contain    ${sponsor}    The Ice Bakery
    Should Not Contain    ${sponsor}    Rock the Rink
    Click    admin-save-sponsor-text
    ${print}=    Save Through Dialog    admin-save-dialog    Save the sponsor report    .txt
    Should Contain    ${print}    The Ice Bakery
    Should Not Contain    ${print}    Rock the Rink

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
    Text Should Contain    admin-game-0    2 songs

Another Computer Sees It Only When It Is Made An Admin
    [Tags]    DC-100
    Restart OVCP Server As Another Computer
    # the first that is let in is the Admin: here it is somebody else
    ${pin}=    The Servers PIN
    ${reply}=    Other Client Sends    PAIR ${pin} Phone
    Should Start With    ${reply}    201
    Wait Until Keyword Succeeds    5s    0.1s    There Is Another PIN    ${pin}
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    ${pin}=    The Servers PIN
    Should Be Visible    pair-dialog
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Text Should Be    server-status    Connected to ${there}
    Should Not Be Visible    setup-tab-admin
    ${me}=    OVCP Name
    Other Client Sends    ROLE "${me}" ADMIN
    Should Be Visible    setup-tab-admin
    Other Client Sends    ROLE "${me}" DJ
    Should Not Be Visible    setup-tab-admin

*** Keywords ***
There Is Another PIN
    [Arguments]    ${old}
    ${pin}=    The Servers PIN
    Should Not Be Equal    ${pin}    ${old}
