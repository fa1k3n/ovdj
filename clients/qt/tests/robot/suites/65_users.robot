*** Settings ***
Documentation     Users of OV DJ Desktop on a box (#925): an Admin adds one, somebody logs in as them on this computer and has their role, and they
...               change their own password. The real engine, with the encrypted ports of a box.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
An Admin Adds A User
    [Tags]    DC-196    DC-199
    Restart OVCP Server As A Box
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    Should Be Visible    pair-dialog
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Should Not Be Visible    pair-dialog
    # nobody can log in yet
    Should Not Be Visible    login-other
    Click    user-add
    Text Should Be    user-title    Add a user
    Type Into    user-name    Kim
    Type Into    user-pass    short
    Click    user-save
    Text Should Contain    user-wrong    at least 8 characters
    Type Into    user-pass    ${FIRST}
    Take Screenshot    user-add
    Click    user-save
    Should Not Be Visible    user-title    timeout=15s
    Text Should Contain    user-0    Kim | Has not logged in yet | DJ | No computer
    OVCP Log Should Not Contain    ${FIRST}

The Engine Password Is The First Admins
    [Tags]    DC-196    DC-199
    Click    password-change
    Type Into    password-new    ${ENGINE}
    Click    password-save
    Text Should Contain    password-state    Set.    timeout=15s
    Text Should Contain    user-0    Admin | Not connected | Admin | No computer
    Text Should Contain    user-1    Kim
    Click    user-1-cog
    Should Be Visible    user-logout
    Take Screenshot    users
    Press Key    Escape
    Should Not Be Visible    user-logout

The Only Admin Is Not Logged In As Less
    [Tags]    DC-196    DC-199
    Log In As    Kim    ${FIRST}
    Text Should Contain    pair-error    This is the only Admin    timeout=15s
    Click    pair-cancel
    Should Not Be Visible    pair-dialog
    Text Should Contain    device-0    This computer | Admin

Somebody Logs In As The User And Has Their Role
    [Tags]    DC-196    DC-199
    # an Admin that is another one
    Click    user-1-cog
    Click    user-role-admin
    Text Should Contain    user-1    Kim | Has not logged in yet | Admin
    Log In As    Kim    wrong-one
    Text Should Be    pair-error    Wrong name or password.    timeout=15s
    Take Screenshot    login
    Type Into    pair-password    ${FIRST}
    Click    pair-go
    Should Not Be Visible    pair-dialog    timeout=15s
    Text Should Contain    device-0    This computer | Admin | Stays | Password, as Kim
    Text Should Contain    user-1    Kim | You | Admin | 1 computer

A User Changes Their Own Password With The Old One
    [Tags]    DC-196    DC-199
    Click    my-password
    Text Should Be    user-title    Change my password
    Type Into    user-old    wrong-one
    Type Into    user-pass    ${SECOND}
    Click    user-save
    Text Should Contain    user-wrong    Wrong password    timeout=15s
    Type Into    user-old    ${FIRST}
    Take Screenshot    user-own
    Click    user-save
    Should Not Be Visible    user-title    timeout=15s
    # this computer is in still
    Text Should Contain    device-0    This computer | Admin | Stays | Password, as Kim
    OVCP Log Should Not Contain    ${SECOND}
    ${kept}=    What Is Kept Of The Pairing
    Should Not Contain    ${kept}    ${SECOND}

With The Engine Password They Are Removed
    [Tags]    DC-196    DC-199
    Log In As    Admin    ${ENGINE}
    Should Not Be Visible    pair-dialog    timeout=15s
    Text Should Contain    user-0    Admin | You | Admin | 1 computer
    Click    user-1-cog
    Click    user-remove
    Text Should Be    remove-title    Remove Kim?
    Click    remove-yes
    Should Not Be Visible    user-1

*** Variables ***
${FIRST}     rink-kiosk-88
${SECOND}    rink-kiosk-89
${ENGINE}    rink-kiosk-90

*** Keywords ***
Log In As
    [Arguments]    ${user}    ${password}
    Click    login-other
    Should Be Visible    pair-dialog
    Type Into    pair-user    ${user}
    Type Into    pair-password    ${password}
    Click    pair-go
