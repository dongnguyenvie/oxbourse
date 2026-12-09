<script setup lang="ts">
import { Heart, Star, TriangleAlert, X } from 'lucide-vue-next';
import { Alert, AlertDescription, AlertTitle } from '~/shared/ui/alert';
import { Avatar, AvatarFallback } from '~/shared/ui/avatar';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '~/shared/ui/card';
import { Checkbox } from '~/shared/ui/checkbox';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '~/shared/ui/dialog';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Separator } from '~/shared/ui/separator';
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
  SheetTrigger,
} from '~/shared/ui/sheet';
import { Skeleton } from '~/shared/ui/skeleton';
import { Switch } from '~/shared/ui/switch';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '~/shared/ui/tooltip';

const tableRows = [
  { member: 'Linh, 27', status: 'Resolved', reports: '1' },
  { member: 'Minh, 31', status: 'Open', reports: '3' },
  { member: 'An, 24', status: 'Banned', reports: '6' },
];
</script>

<template>
  <div class="space-y-5">
    <!-- Buttons -->
    <section class="flex flex-wrap items-center gap-2">
      <Button>Primary</Button>
      <Button variant="secondary">Secondary</Button>
      <Button variant="outline">Outline</Button>
      <Button variant="ghost">Ghost</Button>
      <Button variant="destructive">Destructive</Button>
      <Button class="bg-success text-success-foreground hover:bg-success/90">Success</Button>
      <Button class="bg-warning text-warning-foreground hover:bg-warning/90">Warning</Button>
      <Button class="bg-info text-info-foreground hover:bg-info/90">Info</Button>
    </section>

    <!-- Badges + rating -->
    <section class="flex flex-wrap items-center gap-2">
      <Badge>Default</Badge>
      <Badge variant="secondary">Secondary</Badge>
      <Badge variant="outline">Outline</Badge>
      <Badge variant="destructive">Destructive</Badge>
      <Badge class="bg-success text-success-foreground">Success</Badge>
      <Badge class="bg-warning/10 text-warning">Soft warning</Badge>
      <Badge class="bg-accent text-accent-foreground">Gold</Badge>
    </section>

    <!-- Alerts: solid destructive + soft status pattern -->
    <section class="space-y-2">
      <Alert variant="destructive">
        <TriangleAlert class="size-4" />
        <AlertTitle>Photo rejected</AlertTitle>
        <AlertDescription>This photo breaks the Community Guidelines. Upload another one.</AlertDescription>
      </Alert>
      <div class="rounded-lg border border-warning/25 bg-warning/10 p-3 text-sm">
        <p class="font-semibold text-warning">Message limit reached</p>
        <p class="text-foreground">Your daily messages reset in 4:12:09.</p>
      </div>
      <div class="rounded-lg border border-success/25 bg-success/10 p-3 text-sm">
        <p class="font-semibold text-success">Conversation opened</p>
        <p class="text-foreground">Linh accepted your message. Say hi!</p>
      </div>
      <div class="rounded-lg border border-info/25 bg-info/10 p-3 text-sm">
        <p class="font-semibold text-info">Heads up</p>
        <p class="text-foreground">Add a photo so other members can recognise you.</p>
      </div>
    </section>

    <!-- Form controls -->
    <section class="grid gap-3 sm:grid-cols-2">
      <div class="space-y-1.5">
        <Label for="ds-email">Email</Label>
        <Input id="ds-email" placeholder="you@example.com" />
      </div>
      <div class="space-y-1.5">
        <Label>Language</Label>
        <Select default-value="en">
          <SelectTrigger class="w-full"><SelectValue placeholder="Pick one" /></SelectTrigger>
          <SelectContent>
            <SelectItem value="en">English</SelectItem>
            <SelectItem value="vi">Tiếng Việt</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <label class="flex items-center gap-2 text-sm"
        ><Checkbox default-checked /> Show me in the members list</label
      >
      <label class="flex items-center gap-2 text-sm"
        ><Switch default-checked /> New message notifications</label
      >
    </section>

    <!-- Tabs -->
    <Tabs default-value="members">
      <TabsList>
        <TabsTrigger value="members">Members</TabsTrigger>
        <TabsTrigger value="messages">Messages</TabsTrigger>
        <TabsTrigger value="blocked">Blocked</TabsTrigger>
      </TabsList>
      <TabsContent value="members" class="text-sm text-muted-foreground">3 new members.</TabsContent>
      <TabsContent value="messages" class="text-sm text-muted-foreground">5 conversations.</TabsContent>
      <TabsContent value="blocked" class="text-sm text-muted-foreground">2 blocked members.</TabsContent>
    </Tabs>

    <!-- Table -->
    <div class="rounded-lg border border-border">
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>Member</TableHead>
            <TableHead>Status</TableHead>
            <TableHead class="text-right">Reports</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="row in tableRows" :key="row.member">
            <TableCell class="font-medium">{{ row.member }}</TableCell>
            <TableCell>
              <Badge
                :class="
                  row.status === 'Resolved'
                    ? 'bg-success/10 text-success'
                    : row.status === 'Open'
                      ? 'bg-warning/10 text-warning'
                      : 'bg-destructive/10 text-destructive'
                "
                variant="outline"
              >
                {{ row.status }}
              </Badge>
            </TableCell>
            <TableCell class="text-right">{{ row.reports }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </div>

    <!-- Card / avatar / skeleton / separator -->
    <Card>
      <CardHeader>
        <CardTitle>Linh, 27</CardTitle>
        <CardDescription>Designer · 3 km away</CardDescription>
      </CardHeader>
      <CardContent class="flex items-center gap-3">
        <Avatar><AvatarFallback>L</AvatarFallback></Avatar>
        <Separator orientation="vertical" class="h-8" />
        <div class="flex-1 space-y-1.5">
          <Skeleton class="h-3 w-2/3" />
          <Skeleton class="h-3 w-1/3" />
        </div>
      </CardContent>
      <CardFooter class="justify-center gap-4">
        <span class="flex size-14 items-center justify-center rounded-full bg-card text-pass shadow-lg"
          ><X class="size-7"
        /></span>
        <span class="flex size-11 items-center justify-center rounded-full bg-card text-info shadow-lg"
          ><Star class="size-5"
        /></span>
        <span class="flex size-14 items-center justify-center rounded-full bg-card text-like shadow-lg"
          ><Heart class="size-7"
        /></span>
      </CardFooter>
    </Card>

    <!-- Overlays. NOTE: these teleport to <body>, so they follow the app-level
         (html) theme, not this panel — expected behaviour for the preview. -->
    <section class="flex flex-wrap items-center gap-2">
      <Dialog>
        <DialogTrigger as-child><Button variant="outline" size="sm">Dialog</Button></DialogTrigger>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Block Linh?</DialogTitle>
            <DialogDescription>Linh can no longer message you.</DialogDescription>
          </DialogHeader>
        </DialogContent>
      </Dialog>
      <Sheet>
        <SheetTrigger as-child><Button variant="outline" size="sm">Sheet</Button></SheetTrigger>
        <SheetContent>
          <SheetHeader>
            <SheetTitle>Notification settings</SheetTitle>
            <SheetDescription>Which messages notify you.</SheetDescription>
          </SheetHeader>
        </SheetContent>
      </Sheet>
      <DropdownMenu>
        <DropdownMenuTrigger as-child><Button variant="outline" size="sm">Menu</Button></DropdownMenuTrigger>
        <DropdownMenuContent>
          <DropdownMenuItem>View profile</DropdownMenuItem>
          <DropdownMenuItem>Block</DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem class="text-destructive">Report</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <TooltipProvider>
        <Tooltip>
          <TooltipTrigger as-child><Button variant="outline" size="sm">Tooltip</Button></TooltipTrigger>
          <TooltipContent>Teleports to body — follows the html-level theme.</TooltipContent>
        </Tooltip>
      </TooltipProvider>
    </section>
  </div>
</template>
