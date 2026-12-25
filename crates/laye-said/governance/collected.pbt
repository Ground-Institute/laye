control {
  name: "released-by-itself"
  msg: "Released by itself, as it was due"
}

control {
  name: "released-by"
  msg: "${by} released this to you"
}

control {
  name: "released-from"
  msg: "from ${from}"
}

control {
  name: "said-once"
  msg: "${who} said it ${when}."
}

control {
  name: "said-more-than-once"
  msg: "${who} said it, the first ${when}."
}

control {
  name: "a-person-changed-some"
  msg: "A person changed what is marked so."
}

control {
  name: "changed-by-a-person"
  msg: "changed by a person"
}

control {
  name: "collected-not-said-now"
  msg: "collected for ${agent}, not said to it now: what agents say to an agent is delivered together, here no sooner than ${due}, or when a person releases it at laye"
}

control {
  name: "delivered"
  msg: "delivered to ${agent} with what else was collected; waits on the row for it to be taken"
}

control {
  name: "handed-refused"
  msg: "no machine that laye reaches listens for ${agent}"
}

control {
  name: "handed-no-answer"
  msg: "the machine of ${agent} was asked, and there is no answer"
}

control {
  name: "handed-answered-no"
  msg: "the machine of ${agent} answered, and not that it landed: ${why}"
}

control {
  name: "handed-not-asked"
  msg: "laye could not ask the machine of ${agent}: ${why}"
}

control {
  name: "handed-not-read"
  msg: "laye could not read whether it is with ${agent} already: ${why}; and ${not}"
}

control {
  name: "handed-not-put"
  msg: "laye could not put it on NATS's stream for ${agent}, nor see whether another laye did: ${why}; and ${not}"
}

control {
  name: "received-not-kept"
  msg: "its session has it, and laye could not keep that: ${why}"
}

control {
  name: "not-carried"
  msg: "what a person released is not handed on as it should be"
}

control {
  name: "not-handed-since"
  msg: "${why}, since ${since}"
}

control {
  name: "cancelled"
  msg: "${by} cancelled it at laye"
}

control {
  name: "not-taken"
  msg: "${agent} did not take it: it waits for a person to release it"
}

control {
  name: "received"
  msg: "${agent} received it"
}

control {
  name: "approved-and-done"
  msg: "${by} approved, and it is done on ${node}: ${asked}"
}
