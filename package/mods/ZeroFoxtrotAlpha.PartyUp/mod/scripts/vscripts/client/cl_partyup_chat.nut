untyped
// PartyUp in-game chat: "/p ..." messages go to the Steam party instead of the server,
// and party chat + notices are shown in the game chat box.

global function PartyUp_ClientInit

void function PartyUp_ClientInit()
{
	AddCallback_OnPreSendMessage( PartyUp_OnPreSendMessage )
	thread PartyUp_ChatThink()
}

ClClient_PreMessageStruct function PartyUp_OnPreSendMessage( ClClient_PreMessageStruct message )
{
	string text = strip( message.message )
	string rest
	if ( text == "/p" || text == "/party" )
		rest = ""
	else if ( text.find( "/p " ) == 0 )
		rest = strip( text.slice( 3 ) )
	else if ( text.find( "/party " ) == 0 )
		rest = strip( text.slice( 7 ) )
	else
		return message

	// never send party commands to the game server
	message.sendMessage = false

	switch ( rest.tolower() )
	{
		case "":
		case "help":
			PartyUp_LocalNotice( "/p <message> party chat | /p invite | /p accept | /p leave | /p stay | /p follow" )
			break
		case "invite":
			PartyUp_InviteFriends()
			break
		case "accept":
			if ( !PartyUp_AcceptInvite() )
				PartyUp_LocalNotice( "No pending party invite." )
			break
		case "leave":
			PartyUp_Leave()
			break
		case "stay":
			SetConVarBool( "party_follow", false )
			PartyUp_LocalNotice( "Stopped following the party leader. Type /p follow to turn it back on." )
			break
		case "follow":
			SetConVarBool( "party_follow", true )
			PartyUp_LocalNotice( "Following the party leader." )
			break
		default:
			if ( !PartyUp_Say( rest ) )
				PartyUp_LocalNotice( "You're not in a party. Open the menu and pick Party, or type /p invite." )
	}

	return message
}

void function PartyUp_ChatThink()
{
	for ( ;; )
	{
		wait 0.25
		for ( ;; )
		{
			string line = PartyUp_PollChat()
			if ( line == "" )
				break

			table chat = DecodeJSON( line )
			if ( !( "msg" in chat ) )
				continue

			if ( chat.system )
				NSChatWriteLine( 1, "\x1b[95m[Party] " + chat.msg )
			else
				NSChatWriteLine( 1, "\x1b[111m[Party] " + chat.name + ": \x1b[0m" + chat.msg )
		}
	}
}
