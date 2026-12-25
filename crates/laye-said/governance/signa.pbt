# "can't laye have like a normal API ?"
# "with like openapi json"
# "Signum and Signa"
# "like what QNTX does"
#
# 「[Fable 5.2] What laye's signa and their sigils say of themselves. Each is said here once: the」
# 「[Fable 5.2] openapi document and every surface a sigil is asked over carry these words.」

# "invitations_"
control {
  name: "invitations"
  msg: "The invitations of this laye: the links its administrator made, and who came in by them."
}

# "joined"
control {
  name: "invitations-joined"
  msg: "How many people joined this laye on each of the last 20 days, oldest day first."
}

control {
  name: "invitations-joined-days"
  msg: "20 numbers, a UTC day each, oldest first. The last is today. A day nobody joined is 0."
}

control {
  name: "invitations-joined-today"
  msg: "The UTC day the last number is of."
}

control {
  name: "invitations-joined-undated"
  msg: "How many joined before laye kept the day they did. They are in no day."
}

# "list"
control {
  name: "invitations-list"
  msg: "Every invitation of this laye, numbered in the order it was made, each as claimed, not claimed or expired. One that is not claimed carries its link."
}

control {
  name: "invitations-list-invitations"
  msg: "Each invitation: its number, given once and counting up from 1; its state, which is claimed, not claimed, expired a week after it was made if nobody claimed it, or withdrawn when its administrator took it back; and its link while it is not claimed."
}

# "make"
control {
  name: "invitations-make"
  msg: "Makes one invitation and gives its number and its link."
}

control {
  name: "invitations-make-number"
  msg: "The number of the invitation it made."
}

control {
  name: "invitations-make-link"
  msg: "The link one person can claim it by, within a week."
}

control {
  name: "openapi-of-laye"
  msg: "What laye answers at its own names: every path its Tablet of Reach names and who reaches it, and what each sigil does there."
}
