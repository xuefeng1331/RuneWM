# How RuneWM gets better

These are the rules for every round of improvements. They are short on purpose. If a rule and a clever idea disagree, the rule wins.

## The two rules on top

1. **Test first, write it down, then go on.** Note everything a new thing does. For each note: is that a bug or not? Fix all of the bugs and flaws before starting the next thing.
2. **Question everything, even what works.** Is this the fastest way there is? Does it use too much? Is it too slow? Should it behave like this? Does it do the right thing?

## The loop

1. **Pick.** Choose one feature. Write down what a person can do with it today, and what they can't.
2. **Build.** Add the details that are missing. One theme per round.
3. **Break it.** Test it, then try to break it: no windows, a hundred windows, a tiny screen, a huge scale, animations off, a wrong value in the config, two clicks at once.
4. **Fix.** Find out why something broke before touching it. Every bug that is fixed leaves a test behind.
5. **Ask.** List each new detail and answer the questions below, honestly and in writing.
6. **Go finer.** Every "no" and every "hmm" from step 5 is the work for the next lap. Go on when there are none left.

## The questions

Ask them about every single detail, not about the feature as a whole.

1. Is it good enough, or only the first thing that worked?
2. Would somebody who never read the wiki understand it?
3. Does it look sketchy? Look at a picture of it, not at the code.
4. Is it weird that it works like this? What would a person expect to happen?
5. Can it be changed? Its size, its place, its color, its speed, its letters, on and off?
6. What does it do when there is nothing to show, or far too much?
7. Is it fast enough? What does it cost when nobody looks at it?
8. Does it fit in with the rest, or is it a guest from another desktop?
9. What happens to people who liked it the way it was?

## What always holds

- **Letters first.** RuneWM is made of text. No glass, no blur.
- **Old configs keep working.** A new setting starts out as what RuneWM did before, unless the old way was a bug.
- **Everything can be turned off.** `animations = off` means off.
- **Simple outside, deep inside.** Normal settings use normal words. A setting sits behind Runesmith if it has to be written in a certain way, if it only
  fine-tunes something that already has a simple setting, or if it can easily make things look broken. Everything else is for everybody.
- **What the user has set stays.** A look changes what it is about, never a size, a habit, or something the user chose. There is one button that resets, and it can be undone.
- **Every setting says what it does** in one short line, and shows its effect at once.
- **An animation tells where something came from.** It never makes anybody wait: keys and clicks work while it runs, and a new one takes over from where the old one was.
- **Nothing jumps.** Numbers keep their width, parts of the bar keep their place.
- **Still means still.** When nothing moves, RuneWM draws nothing.

## Safety

- Tests run in a hidden session or in the virtual PC, never on a desktop that somebody is using.
- Every test has a memory limit. A test that was killed is looked into before it runs again.
- Nothing gets installed, and nobody's config is changed.
- No step that can't be undone. Small commits, each one tested.
- Think twice: what is the worst thing this change could do to somebody's files, session or logins? If the answer isn't "nothing", it needs a test for exactly that, or it doesn't go in.
