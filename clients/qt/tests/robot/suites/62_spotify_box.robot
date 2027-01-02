*** Settings ***
Documentation     Spotify on a portable box, which is lent out (#733): the login belongs to the device that made it, ends by itself unless that
...               device keeps it, and says whose account plays. The box is the kit's stand-in, Spotify the simulation, and the hours are
...               seconds (OVDJ_SPOTIFY_LOAN=IDLE,AWAY). The desk comes to the engine as another computer, so it is paired.
Resource          ../resources/common.resource
Library           ../KitStandIn.py
Library           OperatingSystem
Suite Setup       Start A Box With Spotify
Suite Teardown    Run Keywords    Stop OV DJ Desktop    AND    Remove The Kit    AND    Remove Environment Variable    OVDJ_SPOTIFY_LOAN
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Login Is This Device's, And It Is Asked Whether To Keep It
    [Tags]    SP-22    DC-190
    Text Should Contain    spotify-status    Not logged in
    Should Not Be Visible    spotify-keep
    Log In Here
    Text Should Be    spotify-more    This device's Spotify
    Should Be Visible    spotify-keep
    Text Should Contain    spotify-keep-why    Off: you are logged out when the box restarts
    Take Screenshot    spotify-box-mine

Another Device Cannot Keep It, But Can Log Out
    [Tags]    SP-22
    A Tablet Pairs
    FOR    ${on}    IN    ON    OFF
        ${reply}=    Other Client Sends    STREAMING SPOTIFY KEEP ${on}
        Should Start With    ${reply}    403
    END
    ${reply}=    Other Client Sends    STREAMING SPOTIFY LOGOUT
    Should Start With    ${reply}    202
    Text Should Contain    spotify-status    Not logged in

Another Device's Login Says Whose It Is
    [Tags]    SP-22    DC-190
    A Tablet Pairs
    ${page}=    Other Client Reads    STREAMING SPOTIFY LOGIN
    Text Should Contain    spotify-status    Bench tablet is logging in to Spotify
    Should Not Be Visible    spotify-paste
    ${state}=    State Of    ${page}
    # its address is the tablet's alone
    Other Client Sends    STREAMING SPOTIFY CODE "http://127.0.0.1:8898/login?code=abc&state=${state}"
    Text Should Contain    spotify-status    Spotify: Test User's account
    Text Should Be    spotify-more    Logged in from Bench tablet
    Should Not Be Visible    spotify-keep
    Text Should Contain    spotify-others    Bench tablet decides whether it stays logged in
    Take Screenshot    spotify-box-other
    Click    spotify-logout
    Text Should Contain    spotify-status    Not logged in

A Restart Forgets It
    [Tags]    SP-21
    Log In Here
    Restart The Box
    Text Should Contain    spotify-status    Not logged in

A Kept Login Is Back When Its Device Is
    [Tags]    SP-23
    Log In Here
    Click    spotify-keep
    OVCP Log Should Contain    → STREAMING SPOTIFY KEEP ON
    Text Should Contain    spotify-keep-why    You stay logged in until you log out
    Take Screenshot    spotify-box-kept
    Go To Setup    look
    Click    skin-light
    Go To Setup    spotify
    Take Screenshot    spotify-box-light
    Go To Setup    look
    Click    skin-dark
    Go To Setup    spotify
    Restart The Box
    Text Should Contain    spotify-status    Spotify: Test User's account    timeout=10s
    Text Should Be    spotify-more    This device's Spotify
    # Log out ends that too
    Click    spotify-logout
    Text Should Contain    spotify-status    Not logged in
    Restart The Box
    Text Should Contain    spotify-status    Not logged in

Hours Without A Spotify Song End It, But Not A Kept One
    [Tags]    SP-24
    Restart The Box    4,600
    Log In Here
    Text Should Contain    spotify-more    Logged out: no Spotify song for    timeout=12s
    Take Screenshot    spotify-box-idle
    Log In Here
    Click    spotify-keep
    Text Should Contain    spotify-keep-why    You stay logged in until you log out
    Sleep    6s
    Text Should Contain    spotify-status    Spotify: Test User's account
    Click    spotify-logout

Its Device Is Away For Hours
    [Tags]    SP-25
    Restart The Box    600,3
    Log In Here
    Stop Client
    Sleep    7s
    Start Client    --ovcp-terminal
    Text Should Be    ovcp-conn    Connected
    Go To Setup    spotify
    Text Should Contain    spotify-status    Not logged in
    Text Should Contain    spotify-more    was away for

A Device That Is Forgotten Takes Its Login With It
    [Tags]    SP-25
    A Tablet Pairs
    ${page}=    Other Client Reads    STREAMING SPOTIFY LOGIN
    ${state}=    State Of    ${page}
    Other Client Sends    STREAMING SPOTIFY CODE "http://127.0.0.1:8898/login?code=abc&state=${state}"
    Other Client Sends    STREAMING SPOTIFY KEEP ON
    Text Should Be    spotify-more    Logged in from Bench tablet
    OVCP Send    UNPAIR "Bench tablet"
    Text Should Contain    spotify-status    Not logged in
    Text Should Be    spotify-more    Logged out: Bench tablet is no longer paired.
    Take Screenshot    spotify-box-forgotten

The Client ID Is Written In Setup
    [Tags]    SP-12    DC-190
    Should Be Disabled    spotify-app-save
    Type Into    spotify-app    not a client id
    Should Be Disabled    spotify-app-save
    Type Into    spotify-app    4f1c0a7be2d94c58a3067d1be95f20ca
    Click    spotify-app-save
    OVCP Log Should Contain    → STREAMING SPOTIFY APP 4f1c0a7be2d94c58a3067d1be95f20ca
    Text Should Be    spotify-app-save    Change
    Should Be Disabled    spotify-app-save
    # another one logs out whoever is there, and says so before
    Log In Here
    Type Into    spotify-app    5f1c0a7be2d94c58a3067d1be95f20cb
    Text Should Contain    spotify-app-note    logs out whoever is logged in
    Click    spotify-app-save
    Text Should Contain    spotify-status    Not logged in

*** Keywords ***
Start A Box With Spotify
    Make A Kit    1.0
    Set Environment Variable    OVDJ_SPOTIFY_LOAN    600,600
    Start OV DJ Desktop    --spotify-sim
    Restart OVCP Server As Another Computer    --spotify-sim
    Press Key    Tab
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    # the dialog comes by itself, and takes the keys a moment later
    Wait Until Keyword Succeeds    5s    0.1s    Keys Are In    pair-pin
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Text Should Be    pair-pin    ${pin}
    Click    pair-go
    Text Should Be    server-status    Connected to ${there}
    Go To Setup    spotify

Restart The Box
    [Arguments]    ${loan}=600,600
    Set Environment Variable    OVDJ_SPOTIFY_LOAN    ${loan}
    Restart OVCP Server As Another Computer    --spotify-sim
    Text Should Be    ovcp-conn    Connected    timeout=15s

A Tablet Pairs
    # its name is free again, else it would be "Bench tablet 2"
    Other Client Sends    PING
    OVCP Send    UNPAIR "Bench tablet"
    # and Engine has read that before the tablet pairs, which it does on another connection: else the new one is forgotten (#1070)
    ${word}=    Evaluate    "read-" + uuid.uuid4().hex[:8]    modules=uuid
    OVCP Send    PING ${word}
    OVCP Log Should Contain    PONG ${word}
    # a new PIN is printed a moment after a pairing
    Wait Until Keyword Succeeds    5s    0.3s    A Tablet Sends The PIN

A Tablet Sends The PIN
    ${pin}=    The Servers PIN
    ${reply}=    Other Client Sends    PAIR ${pin} "Bench tablet"
    Should Start With    ${reply}    201
    # Spotify is a DJ's (#846)
    OVCP Send    ROLE "Bench tablet" DJ
    Wait Until Keyword Succeeds    5s    0.1s    The Tablet Is A DJ

The Tablet Is A DJ
    ${hello}=    Other Client Reads    HELLO 0.1 "Bench tablet"
    Should Contain    ${hello}    "role":"dj"

Log In Here
    Click    spotify-login
    Text Should Contain    spotify-status    Sign in on Spotify's page
    ${page}=    Wait Until Keyword Succeeds    3s    0.1s    Opened Page
    ${state}=    State Of    ${page}
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=${state}
    Click    spotify-paste-done
    Text Should Contain    spotify-status    Spotify: Test User's account

Opened Page
    ${page}=    Client Opened Page
    Should Not Be Empty    ${page}
    RETURN    ${page}

State Of
    [Arguments]    ${page}
    ${state}=    Evaluate    urllib.parse.parse_qs(urllib.parse.urlsplit($page).query)["state"][0]    modules=urllib.parse
    RETURN    ${state}

Keys Are In
    [Arguments]    ${name}
    ${has}=    Has The Keys    ${name}
    Should Be True    ${has}
