*** Settings ***
Documentation     Spotify against the engine's simulation (--spotify-sim): logging in, adding tracks from links,
...               and a track that cannot play. No Spotify account is needed (SP-10).
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ With Simulated Spotify
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Variables ***
${TRACK}          4uLU6hMCjMI75M1A2tKUQC
${GONE}           0000U6hMCjMI75M1A2tKUQ

*** Test Cases ***
Every Controller Shows That Spotify Is Not Logged In
    [Tags]    SP-05    SP-10
    Go To    settings
    Text Should Contain    spotify-status    Not logged in
    Text Should Contain    spotify-status    (simulated)
    Text Should Be    status-spotify    Spotify: log in
    Engine Message Should Be    spotify    state    out
    Should Not Be Visible    spotify-paste

Logging In With The Address The Browser Ended Up At
    [Tags]    SP-03    SP-05
    Click    spotify-login
    Engine Message Should Be    spotify    state    login
    Text Should Contain    spotify-status    Sign in to Spotify
    ${page}=    Client Opened Page
    Should Start With    ${page}    https://accounts.spotify.com/authorize?
    Should Contain    ${page}    code_challenge_method=S256
    Should Be Visible    spotify-paste
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=not-this-one
    Click    spotify-paste-done
    Text Should Contain    toast    older login
    ${state}=    Evaluate    urllib.parse.parse_qs(urllib.parse.urlsplit($page).query)["state"][0]    modules=urllib.parse
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=${state}
    Click    spotify-paste-done
    Text Should Be    spotify-status    Logged in as Test User (simulated)
    Engine Message Should Be    spotify    user    Test User
    Should Not Be Visible    spotify-paste
    Should Be Visible    spotify-logout
    Text Should Be    status-spotify    Spotify
    Take Screenshot    spotify-logged-in

Logging Out
    [Tags]    SP-04    SP-05
    Click    spotify-logout
    Text Should Contain    spotify-status    Not logged in
    Engine Message Should Be    spotify    state    out

Logging In When The Browser Comes Back On This Computer
    [Tags]    SP-03
    Click    spotify-login
    Engine Message Should Be    spotify    state    login
    ${page}=    Client Opened Page
    ${state}=    Evaluate    urllib.parse.parse_qs(urllib.parse.urlsplit($page).query)["state"][0]    modules=urllib.parse
    # what the browser does after the sign in: the engine, or this client, catches it on 127.0.0.1:8898
    ${reply}=    Evaluate    urllib.request.urlopen("http://127.0.0.1:8898/login?code=abc&state=${state}", timeout=5).read().decode()    modules=urllib.request
    Should Contain    ${reply}    close this page
    Text Should Be    spotify-status    Logged in as Test User (simulated)

A Spotify Link Adds Its Track To The Slot
    [Tags]    SP-06
    Go To    tracks
    Click    tab-pause
    ${before}=    Engine State    slots.2.tracks
    ${n}=    Get Length    ${before}
    Type Into    add-link    https://open.spotify.com/intl-sv/track/${TRACK}?si=0123abcd
    Click    btn-add-link
    Text Should Contain    toast    Added Sim 4uLU6h 1 to Pause music
    Engine State Should Be    slots.2.tracks.${n}.src    spotify
    Engine State Should Be    slots.2.tracks.${n}.path    spotify:track:${TRACK}
    Engine State Should Be    slots.2.tracks.${n}.dur    181.0
    Text Should Be    track-${n}    Sim 4uLU6h 1
    Text Should Be    add-link    ${EMPTY}

An Album Link Adds All Its Tracks
    [Tags]    SP-07
    ${before}=    Engine State    slots.3.tracks
    ${n}=    Get Length    ${before}
    Click    tab-pen
    Type Into    add-link    spotify:album:${TRACK}
    Click    btn-add-link
    Text Should Contain    toast    Added 3 tracks to Penalty
    ${after}=    Engine State    slots.3.tracks
    Length Should Be    ${after}    ${n + 3}

A Link That Is Not Spotify Is Refused
    [Tags]    SP-06
    Type Into    add-link    https://example.com/track/${TRACK}
    Click    btn-add-link
    Text Should Contain    toast    not a Spotify

A Track That Cannot Play Is Skipped And Not Marked As Played
    [Tags]    SP-08
    Controller Sends    {"cmd":"add_link","link":"spotify:track:${GONE}"}
    Controller Sends    {"cmd":"add_link","link":"spotify:track:${TRACK}"}
    Controller Sends    {"cmd":"auto","on":true}
    ${queue}=    Engine State    queue
    ${gone}=    Evaluate    len($queue) - 2
    Controller Sends    {"cmd":"queue_row","i":${gone}}
    Text Should Contain    toast    could not be played: Spotify refused to stream it
    Engine State Should Be    queue.${gone}.st    w
    Engine State Should Be    now.i    ${gone + 1}
    Go To    in-game
    Text Should Be    np-title    Sim 4uLU6h 1
    Take Screenshot    spotify-playing

*** Keywords ***
Start RinkDJ With Simulated Spotify
    Start Engine    True    --spotify-sim
    Start Client
    Client Should Be Connected
    Connect Controller
