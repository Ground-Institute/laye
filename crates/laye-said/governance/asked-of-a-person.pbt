control {
  name: "reach"
  msg: "REACH is '${path}' of ${agent}"
}

control {
  name: "no-name"
  msg: "a key that gave no name"
}

control {
  name: "admit"
  msg: "${who} asks for ROOT (${did})"
}

control {
  name: "admit-on"
  msg: "${who} asks for ROOT on ${node}: everything you can do there (${did})"
}

# "1b is the word, not 'approval' but something that can be put in by the caller, 1a already communicates this is an approval."
control {
  name: "machine-word"
  msg: "machine"
}

control {
  name: "machine"
  msg: "Is ${label} yours? Its Claude sessions then speak as you."
}

# 「[Opus 5.6] The alert's second line, under the agent's name. The question itself is on the activity.」
control {
  name: "asks-you-something"
  msg: "asks you something"
}

# 「[Opus 5.6] Under "<agent> asks", the alert as a question's options come.」
control {
  name: "question-of"
  msg: "${number} of ${of}: ${question}"
}

control {
  name: "asked-again"
  msg: "${question} (again)"
}

# "the phone did not tell me, the activity is still there."
control {
  name: "answered-and-refused"
  msg: "You said ${answer}, and it was refused: ${why}"
}

# 「[Opus 5.6] The alert's second line, where the activity it was answered on is off the phone.」
control {
  name: "your-answer-was-refused"
  msg: "what you allowed was refused"
}

control {
  name: "answered-in-its-terminal"
  msg: "answered in the terminal"
}

# "The live activity starts on the phone. It says A wants to speak to B, and the message."
control {
  name: "wants-to-speak"
  msg: "${agent} wants to speak to ${to}"
}

# "The live activity notifies a second time."
control {
  name: "speaks-soon"
  msg: "${agent} speaks to ${to} in 15 minutes"
}
