*** Settings ***
Documentation     Spotify through the RCP server's simulation (rinkdj-rcp --spotify-sim, built with the feature spotify):
...               logging in from the desktop app's Settings, logging out, and adding tracks from links in Tracks. No
...               Spotify account is needed (SP-10).
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ    --spotify-sim
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Variables ***
${TRACK}          4uLU6hMCjMI75M1A2tKUQC

*** Test Cases ***
The App Shows That Spotify Is Not Logged In
    [Tags]    SP-05    SP-10
    Go To    settings
    Text Should Contain    spotify-status    Not logged in
    Text Should Contain    spotify-status    (simulated)
    Text Should Be    status-spotify    Spotify: log in
    Should Not Be Visible    spotify-paste

Logging In With The Address The Browser Ended Up At
    [Tags]    SP-03    SP-05
    # Spotify's rules are said before it is turned on (SP-14)
    Text Should Contain    spotify-rules    not for games
    Should Be Visible    spotify-rules-link
    Text Should Contain    spotify-login    I understand
    Take Screenshot    spotify-rules
    Click    spotify-login
    RCP Log Should Contain    → STREAMING SPOTIFY LOGIN
    Text Should Contain    spotify-status    Sign in to Spotify
    ${page}=    Wait Until Keyword Succeeds    3s    0.1s    Opened Page
    Should Start With    ${page}    https://accounts.spotify.com/authorize?
    Should Be Visible    spotify-paste
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=not-this-one
    Click    spotify-paste-done
    RCP Log Should Contain    → STREAMING SPOTIFY CODE http://127.0.0.1:8898/login?code=abc&state=not-this-one
    Text Should Contain    toast    log in again
    ${state}=    State Of    ${page}
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=${state}
    Click    spotify-paste-done
    Text Should Be    spotify-status    Logged in as Test User (simulated)
    Should Not Be Visible    spotify-paste
    Should Be Visible    spotify-logout
    Text Should Be    status-spotify    Spotify
    Take Screenshot    spotify-logged-in

Logging Out
    [Tags]    SP-04    SP-05
    Click    spotify-logout
    RCP Log Should Contain    → STREAMING SPOTIFY LOGOUT
    Text Should Contain    spotify-status    Not logged in

Logging In When The Browser Comes Back On This Computer
    [Tags]    SP-03
    Click    spotify-login
    Text Should Contain    spotify-status    Sign in to Spotify
    ${page}=    Wait Until Keyword Succeeds    3s    0.1s    Opened Page
    ${state}=    State Of    ${page}
    # what the browser does after the sign in: the app (or a server on this computer) catches it on 127.0.0.1:8898
    ${reply}=    Evaluate    urllib.request.urlopen("http://127.0.0.1:8898/login?code=abc&state=${state}", timeout=5).read().decode()    modules=urllib.request
    Should Contain    ${reply}    close this page
    Text Should Be    spotify-status    Logged in as Test User (simulated)

A Spotify Link Adds Its Track To The Pad
    [Tags]    SP-06    SP-13
    Go To    tracks
    Text Should Be    tab-0    Home goal
    Click    tab-0
    Type Into    add-link    https://open.spotify.com/intl-sv/track/${TRACK}?si=0123abcd
    Click    btn-add-link
    RCP Log Should Contain    → STREAMING LINK
    RCP Log Should Contain    → LOADBG 1-60 spotify:track:${TRACK}
    Text Should Contain    toast    Added Sim 4uLU6h 1 to Home goal
    Text Should Be    track-0    Sim 4uLU6h 1
    # In-game names it the same, not "Spotify track"
    Go To    in-game
    Text Should Contain    rcp-pad-song-1-60    Sim 4uLU6h 1
    Go To    tracks
    Text Should Be    add-link    ${EMPTY}
    # its cover is shown, not made-up art (#82)
    Click    track-0
    Item Property Should Be    edit-cover    real    true

An Album Link Adds All Its Tracks
    [Tags]    SP-07
    Type Into    add-link    spotify:album:${TRACK}
    Click    btn-add-link
    Text Should Contain    toast    Added 3 songs to Home goal
    Should Be Visible    track-3
    Take Screenshot    spotify-tracks

A Link That Is Not Spotify Is Refused
    [Tags]    SP-06
    Type Into    add-link    https://example.com/track/${TRACK}
    Click    btn-add-link
    Text Should Contain    toast    Not a link

The Level Meter Is Not Shown For Spotify
    [Tags]    DC-65    SP-15
    Go To    in-game
    Should Be Visible    rcp-meter
    RCP Send    PLAY 1-60
    Text Should Contain    rcp-np-title    Sim 4uLU6h
    Should Not Be Visible    rcp-meter
    RCP Send    STOP 1-60 MIX 0
    Text Should Be    rcp-np-title    Nothing playing    timeout=5s
    Should Be Visible    rcp-meter

*** Keywords ***
Opened Page
    ${page}=    Client Opened Page
    Should Not Be Empty    ${page}
    RETURN    ${page}

State Of
    [Arguments]    ${page}
    ${state}=    Evaluate    urllib.parse.parse_qs(urllib.parse.urlsplit($page).query)["state"][0]    modules=urllib.parse
    RETURN    ${state}
