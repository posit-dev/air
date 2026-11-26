<!-- options
[format]
indent-style = "tab"
line-width = 20
-->

```{r}
x<- function(){c(1,2,3,4,5,6,7,8,9,10)}
```

16 characters, not enough to break when we add the space after the `,`.

```r
f(1234567,12345)
```

16 characters + 4 in the prefix lands us right at 20. Uses a line width of 16
internally, so adding the space after the `,` forces a break.

  > ```r
  > f(1234567,12345)
  > ```

16 characters + enough total prefix to put us past 20.

> 12. ```r
>     f(1234567,1234)
>     ```

16 (and 15) characters + 1 `>` + 1 tab. In commonmark, tabs are treated like a
tab stop of 4 characters. The tab here counts as 3 spaces because that gets us
to the next "stop" at the next multiple of 4. That brings us to 20 characters
for the first line and 19 for the second. Adding the space after the `,` causes
the first line to break but not the second.

>	```r
>	f(1234567,12345)
>	f(1234567,1234)
>	```

6 characters, but the prefix is 22 characters. A minimum line width of 1 is
forced internally.

> > > > > > > > > > > ```r
> > > > > > > > > > > f(1,2)
> > > > > > > > > > > ```
