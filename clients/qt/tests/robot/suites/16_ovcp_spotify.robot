*** Settings ***
Documentation     Spotify through the OVCP server's simulation (ovdj-engine --spotify-sim, built with the feature spotify):
...               logging in from the desktop app's Settings, logging out, and adding tracks from links in Media. No
...               Spotify account is needed (SP-10).
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop    --spotify-sim
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Variables ***
${TRACK}          4uLU6hMCjMI75M1A2tKUQC

*** Test Cases ***
The App Shows That Spotify Is Not Logged In
    [Tags]    SP-05    SP-10
    Go To Setup    spotify
    Text Should Contain    spotify-status    Not logged in
    Text Should Contain    spotify-status    (simulated)
    Text Should Be    status-spotify    Spotify: log in
    Should Not Be Visible    spotify-paste

Logging In With The Address The Browser Ended Up At
    [Tags]    SP-03    SP-05
    # Spotify's rules are said before it is turned on (SP-14)
    Text Should Be    spotify-rules    Spotify is for private listening. Use your own files at games.
    Should Be Visible    spotify-rules-link
    Text Should Contain    spotify-login    I understand
    Take Screenshot    spotify-rules
    Click    spotify-login
    OVCP Log Should Contain    → STREAMING SPOTIFY LOGIN
    Text Should Contain    spotify-status    Sign in on Spotify's page
    ${page}=    Wait Until Keyword Succeeds    3s    0.1s    Opened Page
    Should Start With    ${page}    https://accounts.spotify.com/authorize?
    Should Be Visible    spotify-paste
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=not-this-one
    Click    spotify-paste-done
    OVCP Log Should Contain    → STREAMING SPOTIFY CODE http://127.0.0.1:8898/login?code=abc&state=not-this-one
    Text Should Contain    toast    log in again
    ${state}=    State Of    ${page}
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=${state}
    Click    spotify-paste-done
    Text Should Be    spotify-status    Spotify: Test User's account (simulated)
    Should Not Be Visible    spotify-paste
    Should Be Visible    spotify-logout
    Text Should Be    status-spotify    Spotify
    # not a portable box: the login is everybody's here, and nothing asks whether to keep it (#733)
    Should Not Be Visible    spotify-keep
    Should Not Be Visible    spotify-more
    Take Screenshot    spotify-logged-in

Logging Out
    [Tags]    SP-04    SP-05
    Click    spotify-logout
    OVCP Log Should Contain    → STREAMING SPOTIFY LOGOUT
    Text Should Contain    spotify-status    Not logged in

Logging In When The Browser Comes Back On This Computer
    [Tags]    SP-03
    Click    spotify-login
    Text Should Contain    spotify-status    Sign in on Spotify's page
    ${page}=    Wait Until Keyword Succeeds    3s    0.1s    Opened Page
    ${state}=    State Of    ${page}
    # what the browser does after the sign in: the app (or a server on this computer) catches it on 127.0.0.1:8898
    ${reply}=    Evaluate    urllib.request.urlopen("http://127.0.0.1:8898/login?code=abc&state=${state}", timeout=5).read().decode()    modules=urllib.request
    Should Contain    ${reply}    close this page
    Text Should Be    spotify-status    Spotify: Test User's account (simulated)

A Spotify Link Finds Its Track In Media, Which Adds It To A Lane
    [Tags]    SP-06    SP-13
    Go To    tracks
    Type Into    media-search    https://open.spotify.com/intl-sv/track/${TRACK}?si=0123abcd
    OVCP Log Should Contain    → STREAMING LINK
    Text Should Be    media-song-0    Sim 4uLU6h 1
    Click    media-song-0
    # its cover is shown, not made-up art (#82)
    Item Property Should Be    edit-cover    real    true
    Click    media-lane-1-60
    Press Key    E    item=view-tracks
    OVCP Log Should Contain    → LOADBG 1-60 spotify:track:${TRACK}
    Text Should Contain    toast    Added Sim 4uLU6h 1 to Home goal
    # In-game names it the same, not "Spotify track"
    Go To    in-game
    Text Should Contain    ovcp-pad-song-1-60    Sim 4uLU6h 1

A Spotify Song Is Marked In The Editor And In The Lanes
    [Tags]    DC-77
    Go To    tracks
    Item Property Should Be    edit-from    spotify    true
    Text Should Contain    edit-facts    Spotify (simulated)
    # and whose account plays it (#733)
    Text Should Contain    edit-facts    Test User's account
    Go To    planning
    Should Be Visible    plan-spotify
    Click    plan-view-timeline
    Should Be Visible    tl-spotify
    Click    plan-view-covers

An Album Link Lists All Its Tracks
    [Tags]    SP-07
    Go To    tracks
    Type Into    media-search    spotify:album:${TRACK}
    Should Be Visible    media-song-2
    Take Screenshot    spotify-tracks

A Playlist's Songs Go On A Lane In One Go
    [Documentation]    All of a link are first in the Set list's songs (#922); one step back takes them away again.
    [Tags]    DC-197    RP-242
    Go To    planning
    Type Into    plan-search    https://open.spotify.com/playlist/${TRACK}?si=1
    Text Should Be    plan-all    All 3 songs
    Take Screenshot    playlist-link
    Drag    plan-all    plan-1-30
    OVCP Log Should Contain    → LOADBG 1-30 spotify:track:1uLU6hMCjMI75M1A2tKUQC PLAN
    OVCP Log Should Contain    → LOADBG 1-30 spotify:track:3uLU6hMCjMI75M1A2tKUQC PLAN
    Take Screenshot    playlist-on-a-lane
    Text Should Be    plan-1-30-note    3 songs · 9:06
    Click    plan-undo
    Text Should Be    plan-1-30-note    Empty
    # in the timeline the same
    Click    plan-view-timeline
    Drag    plan-all    tl-1-30
    Text Should Contain    tl-1-30-note    3 songs
    Click    plan-undo
    Text Should Contain    tl-1-30-note    Empty
    # beside a mix, never into it
    OVCP Send    LOADBG 1-30 goals/rock-the-rink
    OVCP Send    LOADBG 1-30 goals/rock-the-rink AUTO
    Text Should Contain    tl-1-30-0    →
    Drag    plan-all    tl-1-30-0    at=0.6
    OVCP Log Should Contain    → LOADBG 1-30 spotify:track:1uLU6hMCjMI75M1A2tKUQC PLAN 3
    Text Should Contain    tl-1-30-note    4 mixes
    Click    plan-undo
    Should Not Be Visible    tl-1-30-1
    Text Should Contain    tl-1-30-0    →
    OVCP Send    CLEAR 1-30 PLAN 1 COUNT 2
    Click    plan-view-covers
    Type Into    plan-search    https://open.spotify.com/playlist/0000U6hMCjMI75M1A2tKUQ
    Text Should Contain    plan-tip    Spotify only gives the songs of your own playlists
    Should Not Be Visible    plan-all
    Type Into    plan-search    https://open.spotify.com/playlist/0002U6hMCjMI75M1A2tKUQ
    Text Should Contain    plan-tip    Log in to Spotify once more
    Take Screenshot    playlist-log-in-again
    Go To Setup    look
    Wait Until Keyword Succeeds    10s    0.5s    Click    skin-light
    Go To    planning
    Type Into    plan-search    https://open.spotify.com/playlist/${TRACK}?si=1
    Text Should Be    plan-all    All 3 songs
    Drag    plan-all    plan-1-30
    Text Should Be    plan-1-30-note    3 songs · 9:06
    Take Screenshot    playlist-light
    Click    plan-undo
    Text Should Be    plan-1-30-note    Empty
    Go To Setup    look
    Click    skin-dark
    Go To    planning
    Type Into    plan-search    ${EMPTY}

A Link That Is Not Spotify Is Refused
    [Tags]    SP-06
    Type Into    media-search    https://example.com/track/${TRACK}
    Text Should Contain    toast    Not a link

Spotify Is Not Measured And In-game Says So
    [Tags]    DC-59    DC-65    SP-15    RP-97
    Go To    in-game
    # for a song of a file it is there
    OVCP Send    PLAY 1-20 pause/organ-loop
    Should Be Visible    ovcp-meter
    Should Not Be Visible    ovcp-unmeasured
    OVCP Send    STOP 1-20 MIX 0
    OVCP Send    PLAY 1-60
    Text Should Contain    ovcp-np-title    Sim 4uLU6h
    Text Should Be    ovcp-unmeasured    Spotify's sound is not measured, under Spotify's rules.
    Should Be Visible    ovcp-unmeasured
    Should Be Visible    ovcp-bars
    Text Should Be    ovcp-meter    –
    Take Screenshot    spotify-not-measured
    OVCP Send    STOP 1-60 MIX 0
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s

A Spotify Song That Never Starts Leaves The Break Music Playing
    [Tags]    RP-186
    # the simulation's track whose ID begins with 0001 never sounds
    Go To    tracks
    Type Into    media-search    https://open.spotify.com/track/0001U6hMCjMI75M1A2tKUQ
    Text Should Be    media-song-0    Sim 0001U6 1
    OVCP Send    CLEAR 1-60
    OVCP Send    LOADBG 1-60 spotify:track:0001U6hMCjMI75M1A2tKUQ
    OVCP Send    PLAY 1-20 spotify:track:${TRACK}
    Go To    in-game
    Text Should Be    ovcp-pad-state-1-20    PLAYING
    Click    ovcp-pad-1-60
    Text Should Be    ovcp-pad-state-1-60    LOADING …
    Text Should Be    ovcp-pad-state-1-20    PLAYING
    Take Screenshot    spotify-loading
    Wait Until Keyword Succeeds    8s    0.2s    Text Should Contain    ovcp-warning    could not be started from Spotify
    Text Should Be    ovcp-pad-state-1-20    PLAYING
    Take Screenshot    spotify-no-start

*** Keywords ***
Opened Page
    ${page}=    Client Opened Page
    Should Not Be Empty    ${page}
    RETURN    ${page}

State Of
    [Arguments]    ${page}
    ${state}=    Evaluate    urllib.parse.parse_qs(urllib.parse.urlsplit($page).query)["state"][0]    modules=urllib.parse
    RETURN    ${state}
